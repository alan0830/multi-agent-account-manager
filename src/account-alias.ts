import { escapeHtml, t, tHtml } from "./i18n";
import type { AccountKey } from "./types";

export const ACCOUNT_ALIAS_MAX_LENGTH = 60;

export function renderAccountAliasEditButton(account: AccountKey, icon: string, showText = false): string {
  const label = tHtml("修改备注名称");
  return `<button class="account-alias-edit-btn" data-provider-id="${escapeHtml(account.providerId)}" data-rename-uuid="${escapeHtml(account.uuid)}" data-rename-alias="1" title="${label}" aria-label="${label}" type="button">${icon}${showText ? `<span>${label}</span>` : ""}</button>`;
}

export function renderAccountAliasEditor(overlayClass: string, draft: string, saving: boolean, error?: string): string {
  return `
    <div class="${overlayClass}" role="dialog" aria-modal="true" aria-labelledby="account-alias-editor-title">
      <div class="modal-card account-alias-editor">
        <div class="modal-title" id="account-alias-editor-title">${tHtml("修改备注名称")}</div>
        <label class="modal-desc" for="modal-alias-input">${tHtml("备注名称")}</label>
        <input id="modal-alias-input" class="modal-input" maxlength="${ACCOUNT_ALIAS_MAX_LENGTH}" autocomplete="off" value="${escapeHtml(draft)}" ${saving ? "disabled" : ""} />
        <div class="modal-hint">${tHtml("只修改本机显示名称，不影响登录状态、Cookie 或代理设置。")}</div>
        ${error ? `<div id="modal-error-box" class="update-error-box" role="alert">${escapeHtml(error)}</div>` : ""}
        <div class="modal-footer">
          <button id="modal-cancel-btn" class="btn" type="button" ${saving ? "disabled" : ""}>${tHtml("取消")}</button>
          <button id="modal-confirm-btn" class="btn primary" type="button" ${saving ? "disabled" : ""}>${saving ? tHtml("保存中...") : tHtml("保存")}</button>
        </div>
      </div>
    </div>`;
}

export function prepareAccountAliasRename(account: AccountKey, draft: string, originalDisplay: string):
  | { kind: "invalid"; error: string }
  | { kind: "unchanged" }
  | { kind: "rename"; args: { providerId: string; uuid: string; alias: string } } {
  const alias = draft.trim();
  if (!alias) return { kind: "invalid", error: t("备注名称不能为空") };
  if (alias === originalDisplay.trim()) return { kind: "unchanged" };
  if (alias.length > ACCOUNT_ALIAS_MAX_LENGTH) return { kind: "invalid", error: t("备注名称最多 60 个字符") };
  return { kind: "rename", args: { providerId: account.providerId, uuid: account.uuid, alias } };
}
