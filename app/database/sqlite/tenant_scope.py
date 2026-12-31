"""Application-enforced tenant isolation for SQLite sessions.

SQLite has no PostgreSQL row-level security. Install this filter after importing
all ORM models and bind the authenticated tenant to each business session.
Service methods must still validate company membership and avoid unscoped raw
SQL for tenant-owned business data.
"""
from __future__ import annotations

from typing import Any
from uuid import UUID

from sqlalchemy import event
from sqlalchemy.orm import Session, with_loader_criteria

_TENANT_MODELS: set[type[Any]] = set()
_LISTENERS_INSTALLED = False


class TenantScopeError(RuntimeError):
    """Raised when a session attempts to cross its authenticated tenant."""


def install_tenant_scope(base: Any) -> None:
    """Register tenant-aware mapped classes and install session guardrails.

    Call once during application startup, after importing all ORM model modules.
    """
    global _LISTENERS_INSTALLED
    for mapper in base.registry.mappers:
        if "tenant_id" in mapper.columns:
            _TENANT_MODELS.add(mapper.class_)

    if _LISTENERS_INSTALLED:
        return

    @event.listens_for(Session, "do_orm_execute")
    def _apply_tenant_filter(execute_state: Any) -> None:
        tenant_id = execute_state.session.info.get("tenant_id")
        if tenant_id is None:
            return
        for model in tuple(_TENANT_MODELS):
            execute_state.statement = execute_state.statement.options(
                with_loader_criteria(
                    model,
                    lambda entity: entity.tenant_id == tenant_id,
                    include_aliases=True,
                )
            )

    @event.listens_for(Session, "before_flush")
    def _validate_tenant_writes(
        session: Session, _flush_context: Any, _instances: Any
    ) -> None:
        tenant_id = session.info.get("tenant_id")
        if tenant_id is None:
            return
        for instance in (*session.new, *session.dirty, *session.deleted):
            if type(instance) not in _TENANT_MODELS:
                continue
            record_tenant = getattr(instance, "tenant_id")
            if record_tenant is None and instance in session.new:
                setattr(instance, "tenant_id", tenant_id)
            elif record_tenant != tenant_id:
                raise TenantScopeError(
                    "A tenant-scoped session cannot write another tenant's row."
                )

    _LISTENERS_INSTALLED = True


def bind_tenant(session: Session, tenant_id: UUID) -> None:
    """Bind the authenticated tenant to a session before business queries."""
    if not isinstance(tenant_id, UUID):
        raise TypeError("tenant_id must be a UUID")
    existing = session.info.get("tenant_id")
    if existing is not None and existing != tenant_id:
        raise TenantScopeError("A session cannot be rebound to another tenant.")
    session.info["tenant_id"] = tenant_id
