"""Application-enforced tenant isolation for SQLite sessions.

SQLite has no PostgreSQL row-level security. Every tenant-scoped ORM query is
therefore filtered using the tenant bound to the session after authentication.
This is a defence-in-depth layer; service methods must still validate company
membership and must not use unscoped raw SQL for business data.
"""
from __future__ import annotations

from uuid import UUID

from sqlalchemy import event
from sqlalchemy.orm import Session, with_loader_criteria

from app.shared.base import Base


class TenantScopeError(RuntimeError):
    """Raised when a session attempts to cross its authenticated tenant."""


def _tenant_models() -> tuple[type[object], ...]:
    """Return registered mapped classes that carry a tenant_id column."""
    models: list[type[object]] = []
    for mapper in Base.registry.mappers:
        if "tenant_id" in mapper.columns:
            models.append(mapper.class_)
    return tuple(models)


@event.listens_for(Session, "do_orm_execute")
def _apply_tenant_filter(execute_state: object) -> None:
    state = execute_state
    session = state.session
    tenant_id = session.info.get("tenant_id")
    if tenant_id is None:
        return

    for model in _tenant_models():
        state.statement = state.statement.options(
            with_loader_criteria(
                model,
                lambda entity: entity.tenant_id == tenant_id,
                include_aliases=True,
            )
        )


@event.listens_for(Session, "before_flush")
def _validate_tenant_writes(session: Session, _flush_context: object, _instances: object) -> None:
    tenant_id = session.info.get("tenant_id")
    if tenant_id is None:
        return

    for instance in (*session.new, *session.dirty, *session.deleted):
        if not hasattr(instance, "tenant_id"):
            continue
        record_tenant = getattr(instance, "tenant_id")
        if record_tenant is None and instance in session.new:
            setattr(instance, "tenant_id", tenant_id)
        elif record_tenant != tenant_id:
            raise TenantScopeError("A tenant-scoped session cannot write another tenant's row.")


def bind_tenant(session: Session, tenant_id: UUID) -> None:
    """Bind the authenticated tenant to a session before business queries."""
    if not isinstance(tenant_id, UUID):
        raise TypeError("tenant_id must be a UUID")
    existing = session.info.get("tenant_id")
    if existing is not None and existing != tenant_id:
        raise TenantScopeError("A session cannot be rebound to another tenant.")
    session.info["tenant_id"] = tenant_id
