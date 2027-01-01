import type {
  CreateReturnPayload,
  InvoiceDetail,
  InvoiceFilters,
  InvoicePrintData,
  InvoiceStats,
  InvoiceSummary,
  SaleReturn,
} from "@/modules/sales/types";
import { invoke } from "@/shared/utils/invoke";

export function getInvoiceStats() {
  return invoke<InvoiceStats>("get_invoice_stats");
}

export function listInvoices(filters: InvoiceFilters) {
  return invoke<InvoiceSummary[]>("list_invoices", { filters });
}

export function getInvoiceDetail(invoiceId: number | null) {
  return invoke<InvoiceDetail>("get_invoice_detail", { invoiceId });
}

export function createReturn(payload: CreateReturnPayload) {
  return invoke<SaleReturn>("create_return", { payload }, { toast: false });
}

export function getInvoicePrintData(invoiceId: number) {
  return invoke<InvoicePrintData>("get_invoice_print_data", { invoiceId }, { toast: false });
}

