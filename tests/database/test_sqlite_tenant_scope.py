from __future__ import annotations

from uuid import uuid4

import pytest
from sqlalchemy import String, Uuid, create_engine, select
from sqlalchemy.orm import DeclarativeBase, Mapped, Session, mapped_column

from app.database.sqlite.tenant_scope import (
    TenantScopeError,
    bind_tenant,
    install_tenant_scope,
)


class TestBase(DeclarativeBase):
    pass


class TenantRecord(TestBase):
    __tablename__ = "tenant_scope_test_record"

    id: Mapped[int] = mapped_column(primary_key=True)
    tenant_id: Mapped[object] = mapped_column(Uuid(as_uuid=True), nullable=False)
    label: Mapped[str] = mapped_column(String(40), nullable=False)


install_tenant_scope(TestBase)


@pytest.fixture
def tenant_db(tmp_path):
    engine = create_engine(f"sqlite:///{tmp_path / 'tenant-scope.sqlite3'}")
    TestBase.metadata.create_all(engine)
    tenant_a, tenant_b = uuid4(), uuid4()
    with Session(engine) as session:
        session.add_all(
            [
                TenantRecord(tenant_id=tenant_a, label="A"),
                TenantRecord(tenant_id=tenant_b, label="B"),
            ]
        )
        session.commit()
    try:
        yield engine, tenant_a, tenant_b
    finally:
        engine.dispose()


def test_reads_are_filtered_to_bound_tenant(tenant_db):
    engine, tenant_a, _tenant_b = tenant_db
    with Session(engine) as session:
        bind_tenant(session, tenant_a)
        rows = session.scalars(select(TenantRecord)).all()
        assert [row.label for row in rows] == ["A"]


def test_cross_tenant_insert_is_rejected(tenant_db):
    engine, tenant_a, tenant_b = tenant_db
    with Session(engine) as session:
        bind_tenant(session, tenant_a)
        session.add(TenantRecord(tenant_id=tenant_b, label="cross-tenant"))
        with pytest.raises(TenantScopeError):
            session.flush()


def test_session_cannot_be_rebound_to_another_tenant(tenant_db):
    engine, tenant_a, tenant_b = tenant_db
    with Session(engine) as session:
        bind_tenant(session, tenant_a)
        with pytest.raises(TenantScopeError):
            bind_tenant(session, tenant_b)
