import { useId, useState } from "react";
import { api, toAppError, type VendorChange, type VendorView } from "../../api";
import { Group, matching, PopUpButton, Row, SettingsFilter } from "@burrow/ui";
import { Modal } from "../../components/Modal";
import { t, useT } from "../../i18n";
import { useVendors } from "../../queries/documents";
import { undoToast } from "../../lib/undoToast";
import { useOneAtATime } from "../../lib/oneAtATime";
import { confirm } from "../../components/ConfirmSheet";

interface VendorSheetProps {
  vendor: VendorView;
  /** The vendors it can merge into. */
  others: VendorView[];
  items: { key: string; label: string }[];
  onClose: () => void;
}

/** Renames a vendor, sets its default item, merges it into another or deletes it when unused. */
function VendorSheet({ vendor, others, items, onClose }: VendorSheetProps) {
  const id = useId();
  const { vendors: text, common } = useT().settings;
  const [name, setName] = useState(vendor.name);
  const [item, setItem] = useState(vendor.defaultItemKey ?? "");
  const [into, setInto] = useState("");
  const [error, setError] = useState<string | null>(null);
  const once = useOneAtATime();
  /** One change, one undo step: the name and the default item are saved together. */
  const run = (change: VendorChange) => {
    once(() =>
      api
        .vendorChange(vendor.id, change)
        .then((label) => {
          if (label) undoToast(label);
          onClose();
        })
        .catch((e: unknown) => {
          const failure = toAppError(e);
          setError(failure.field?.message ?? failure.message);
        }),
    );
  };
  const save = () => run({ kind: "save", name, key: item || null });
  const merge = async () => {
    const target = others.find((o) => o.id === into);
    if (!target) return;
    const words = t().settings.vendors;
    const merged = await confirm({
      title: words.mergeTitle(vendor.name, target.name),
      text: words.mergeText(vendor.name, target.name),
      action: words.mergeAction,
      run: () => api.vendorChange(vendor.id, { kind: "mergeInto", into }).then((label) => label && undoToast(label)),
    });
    if (merged) onClose();
  };
  return (
    <Modal labelledBy={id} className="sheet--narrow" onClose={onClose}>
      <h2 id={id}>{text.sheetTitle}</h2>
      <div className="rule-form">
        <div className="form-field">
          <label htmlFor={`${id}-name`}>{text.name}</label>
          <input id={`${id}-name`} className="input" value={name} autoFocus onChange={(e) => setName(e.target.value)} />
          <span className="form-check__desc">{text.nameHelp}</span>
        </div>
        <div className="form-field">
          <label htmlFor={`${id}-item`}>{text.itemLabel}</label>
          <PopUpButton
            id={`${id}-item`}
            value={item}
            options={[{ value: "", label: text.lastItem }, ...items.map((i) => ({ value: i.key, label: i.label }))]}
            onChange={setItem}
          />
        </div>
        {others.length > 0 && (
          <div className="form-field">
            <label htmlFor={`${id}-merge`}>{text.mergeInto}</label>
            <div className="add-doc__field">
              <PopUpButton
                id={`${id}-merge`}
                value={into}
                options={[{ value: "", label: text.chooseVendor }, ...others.map((o) => ({ value: o.id, label: o.name }))]}
                onChange={setInto}
              />
              <button type="button" className="btn" disabled={!into} onClick={() => void merge()}>
                {text.mergeButton}
              </button>
            </div>
          </div>
        )}
        <div className="form-field__error" role={error ? "alert" : undefined}>
          {error ?? ""}
        </div>
        <div className="actions">
          {vendor.unused && (
            <button type="button" className="btn btn--danger-text rule-form__delete" onClick={() => run({ kind: "delete" })}>
              {common.delete}
            </button>
          )}
          <button type="button" className="btn" onClick={onClose}>
            {common.cancel}
          </button>
          <button type="button" className="btn btn--primary" onClick={save}>
            {common.save}
          </button>
        </div>
      </div>
    </Modal>
  );
}

/** Settings → Vendors: every vendor with its documents and item. */
export function VendorsPage() {
  const { data } = useVendors();
  const [editing, setEditing] = useState<VendorView | null>(null);
  const { vendors: text, common } = useT().settings;
  const [query, setQuery] = useState("");
  const shown = matching(data?.vendors ?? [], query, (v) => [v.name, v.detail]);
  return (
    <>
      <SettingsFilter value={query} onChange={setQuery} label={text.search} placeholder={text.search} />
      <Group title={text.list} anchor="vendor-list">
        {data?.vendors.length === 0 && <Row label={text.none} description={text.noneDescription} />}
        {data && data.vendors.length > 0 && shown.length === 0 && <Row label={text.noMatch(query)} />}
        {shown.map((v) => (
          <Row key={v.id} label={v.name} description={v.detail}>
            <button className="btn btn--small" onClick={() => setEditing(v)}>
              {common.edit}
            </button>
          </Row>
        ))}
      </Group>
      <Group title={text.rules} anchor="vendor-rules">
        <Row label={text.defaultItem} description={text.defaultItemDescription} />
        <Row label={text.deleteVendor} description={text.deleteVendorDescription} />
      </Group>
      {editing && data && <VendorSheet vendor={editing} others={data.vendors.filter((v) => v.id !== editing.id)} items={data.items} onClose={() => setEditing(null)} />}
    </>
  );
}
