"""Clothing retail catalogue endpoints for styles and size/color SKUs."""
from __future__ import annotations

from typing import Annotated
from uuid import UUID

from fastapi import APIRouter, Depends, status
from pydantic import BaseModel, Field

from app.api.deps import PrincipalDep, TenantSessionDep, UnitOfWorkDep, require_company_permission
from app.modules.identity.service import CompanyAccess
from app.modules.retail import service

router = APIRouter(prefix="/retail", tags=["retail"])


class RetailVariantIn(BaseModel):
    sku: Annotated[str, Field(min_length=1, max_length=60)]
    size_label: Annotated[str, Field(min_length=1, max_length=40)]
    color_label: Annotated[str, Field(min_length=1, max_length=60)]
    selling_price_minor: Annotated[int, Field(ge=0)]
    barcode: Annotated[str | None, Field(max_length=80)] = None
    color_hex: Annotated[str | None, Field(pattern=r"^#[0-9A-Fa-f]{6}$")] = None


class RetailProductIn(BaseModel):
    style_code: Annotated[str, Field(min_length=1, max_length=50)]
    name_ar: Annotated[str, Field(min_length=1, max_length=200)]
    name_en: Annotated[str | None, Field(max_length=200)] = None
    category: Annotated[str, Field(min_length=1, max_length=100)] = "ملابس"
    brand: Annotated[str | None, Field(max_length=100)] = None
    season: Annotated[str | None, Field(max_length=50)] = None
    description: Annotated[str | None, Field(max_length=500)] = None
    variants: Annotated[list[RetailVariantIn], Field(min_length=1, max_length=100)]


class RetailVariantOut(BaseModel):
    id: UUID
    item_id: UUID
    sku: str
    barcode: str | None
    size_label: str
    color_label: str
    color_hex: str | None
    selling_price_minor: int
    quantity_on_hand: str
    stock_value_minor: int
    item_name_ar: str


class RetailProductOut(BaseModel):
    id: UUID
    style_code: str
    name_ar: str
    name_en: str | None
    category: str
    brand: str | None
    season: str | None
    description: str | None
    is_active: bool
    variants: list[RetailVariantOut]


def _output(view: service.RetailProductView) -> RetailProductOut:
    product = view.product
    return RetailProductOut(
        id=product.id,
        style_code=product.style_code,
        name_ar=product.name_ar,
        name_en=product.name_en,
        category=product.category,
        brand=product.brand,
        season=product.season,
        description=product.description,
        is_active=product.is_active,
        variants=[
            RetailVariantOut(
                id=entry.variant.id,
                item_id=entry.item.id,
                sku=entry.variant.sku,
                barcode=entry.variant.barcode,
                size_label=entry.variant.size_label,
                color_label=entry.variant.color_label,
                color_hex=entry.variant.color_hex,
                selling_price_minor=entry.variant.selling_price_minor,
                quantity_on_hand=str(entry.item.quantity_on_hand),
                stock_value_minor=entry.item.stock_value_minor,
                item_name_ar=entry.item.name_ar,
            )
            for entry in view.variants
        ],
    )


@router.post(
    "/products",
    response_model=RetailProductOut,
    status_code=status.HTTP_201_CREATED,
    summary="Create a clothing style with size/color variants",
)
async def create_retail_product(
    payload: RetailProductIn,
    unit_of_work: UnitOfWorkDep,
    principal: PrincipalDep,
    company: Annotated[CompanyAccess, Depends(require_company_permission("inventory.manage"))],
) -> RetailProductOut:
    """Create a style and its SKU-specific stock items in one transaction."""
    view = await service.create_product(
        unit_of_work,
        tenant_id=principal.tenant_id,
        actor_user_id=principal.user_id,
        payload=service.ProductInput(
            company_id=company.id,
            style_code=payload.style_code,
            name_ar=payload.name_ar,
            name_en=payload.name_en,
            category=payload.category,
            brand=payload.brand,
            season=payload.season,
            description=payload.description,
            variants=tuple(service.VariantInput(**variant.model_dump()) for variant in payload.variants),
        ),
    )
    return _output(view)


@router.get("/products", response_model=list[RetailProductOut], summary="List clothing styles")
async def read_retail_products(
    session: TenantSessionDep,
    principal: PrincipalDep,
    company: Annotated[CompanyAccess, Depends(require_company_permission("report.view"))],
) -> list[RetailProductOut]:
    """List clothing styles with each variant's live stock and selling price."""
    rows = await service.list_products(
        session, tenant_id=principal.tenant_id, company_id=company.id
    )
    return [_output(row) for row in rows]
