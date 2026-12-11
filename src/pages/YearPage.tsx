import { useEffect, useRef, useState } from "react";
import { Car, Copy, Euro, ExternalLink, FileText, Landmark, Trash2 } from "lucide-react";
import { api, type AttentionKind, type AttentionView, type FilingTab, type KennzahlView, type MonthView, type YearRow } from "../api";
import { startAddDocument } from "../documents/addFlow";
import { AssignLineButton } from "../year/AssignLineButton";
import { copyText } from "../lib/clipboard";
import { showError } from "../lib/undoToast";
import { useYearKeys } from "../components/YearStepper";
import { useSettings } from "../queries/settings";
import { useTaxYears } from "../queries/taxYears";
import { useYearPage } from "../queries/year";
import type { YearView } from "../state/route";
import { useStore } from "../state/store";
import { AddButton, AddEntry } from "../year/AddEntry";
import { PayslipPanel } from "../year/PayslipPanel";
import { QuestionRow } from "../year/QuestionRow";
import { YearMenu } from "../year/YearMenu";
import { YearNotesView } from "../year/notes/YearNotesView";
import { optionKeyTitles, useOptionDigits } from "../commands/pageKeys";
import { attachEvidence, deleteEntry, openEvidence } from "../year/entryActions";
import { EmptyPage } from "./EmptyPage";
import { t, useT } from "../i18n";
import { SegmentedControl, toast } from "@burrow/ui";


const ROW_ICONS = { document: FileText, line: Landmark, amount: Euro, trip: Car };

function AttachButton({ year, entryId }: { year: number; entryId: string }) {
  const text = useT().pages.year;
  return (
    <button className="btn btn--small" onClick={() => attachEvidence(year, entryId)}>
      {text.attachPdf}
    </button>
  );
}

function Row({ row, year, withAmount, open }: { row: YearRow; year: number; withAmount: boolean; open: boolean }) {
  const navigate = useStore((s) => s.navigate);
  const isEntry = row.kind === "amount" || row.kind === "trip";
  const onOpen =
    row.kind === "document"
      ? () => navigate({ page: "document", documentId: row.id, year })
      : row.kind === "amount" && !row.attach
        ? () => openEvidence(year, row.id)
        : undefined;
  const Icon = ROW_ICONS[row.kind];
  const text = useT().pages.year;
  return (
    <div className="year-row-wrap">
      <button data-row={row.id} className="year-row" onClick={onOpen} disabled={!onOpen}>
        <Icon size={15} strokeWidth={1.8} className="docs-row__icon" />
        <span className="year-row__title">{row.title}</span>
        {row.draft && <span className="pill pill--dashed">{text.draft}</span>}
        {row.carriedFrom && <span className="pill">{text.carriedFrom(row.carriedFrom)}</span>}
        <span className="add-doc__hint year-row__detail">{row.detail}</span>
        {withAmount && <span className="year-row__amount">{row.amount}</span>}
      </button>
      {isEntry && open && (
        <span className="year-row__actions">
          {row.attach && <AttachButton year={year} entryId={row.id} />}
          <button className="icon-btn" aria-label={text.delete(row.title)} onClick={() => deleteEntry(year, row.id)}>
            <Trash2 size={14} />
          </button>
        </span>
      )}
    </div>
  );
}

/** The page an item points to, such as the BMF Pendlerrechner, opened in the browser. */
function ItemLink({ item, year }: { item: KennzahlView; year: number }) {
  if (!item.link) return null;
  return (
    <button type="button" className="link-btn kennzahl__link" onClick={() => void api.yearOpenLink(year, item.key).catch(showError)}>
      {item.link} <ExternalLink size={11} />
    </button>
  );
}

/** One category while recording: its plain name and examples, its entries and "+ Add"; no Kennzahl. */
function Category({ item, year, open }: { item: KennzahlView; year: number; open: boolean }) {
  const [adding, setAdding] = useState(false);
  const empty = item.rows.length === 0;
  return (
    <section className={empty ? "kennzahl kennzahl--empty" : "kennzahl"} aria-label={item.label}>
      <div className="kennzahl__head">
        <span className="kennzahl__name category__text">
          {item.label}
          {item.examples && <span className="add-doc__hint category__examples">{item.examples}</span>}
          <ItemLink item={item} year={year} />
        </span>
        {open && <AddButton item={item} adding={adding} onToggle={() => setAdding((a) => !a)} />}
        {/* Always there and of one width, so "+ Add" stays put when the first entry brings a total. */}
        <span className="year-row__amount category__total">{empty ? "" : item.total}</span>
      </div>
      {item.rows.map((row) => (
        <Row key={row.id} row={row} year={year} withAmount={item.rows.length > 1} open={open} />
      ))}
      {open && adding && <AddEntry year={year} item={item} onDone={() => setAdding(false)} />}
    </section>
  );
}

/** One Kennzahl as FinanzOnline wants it: number, legal name, the value to copy and what the tax office does with it. */
function Kennzahl({ item, year }: { item: KennzahlView; year: number }) {
  const text = useT().pages.year;
  const copy = () =>
    copyText(item.copy)
      .then(() => toast("success", t().pages.year.copied(item.copy, item.kz)))
      .catch(showError);
  return (
    <section className={item.rows.length === 0 ? "kennzahl kennzahl--empty" : "kennzahl"} aria-label={`KZ ${item.kz} ${item.name}`}>
      <div className="kennzahl__head">
        <span className="mono kennzahl__kz">KZ {item.kz}</span>
        <span className="kennzahl__name">{item.name}</span>
        {item.reported ? (
          <span className="pill">{text.notCounted}</span>
        ) : (
          <button className="copy-btn" onClick={() => void copy()} aria-label={text.copy(item.copy, item.kz)}>
            {item.total}
            <Copy size={13} />
          </button>
        )}
      </div>
      {item.rows.map((row) => (
        <Row key={row.id} row={row} year={year} withAmount={item.rows.length > 1} open={false} />
      ))}
      {item.hint && <div className="kennzahl__note">{item.hint}</div>}
      {item.link && (
        <div className="kennzahl__note">
          <ItemLink item={item} year={year} />
        </div>
      )}
      {item.note && <div className="kennzahl__note">{item.note}</div>}
    </section>
  );
}

/** Rows shown before "Show all": a long list hides the sections below it. */
const ATTENTION_SHOWN = 5;


/** What needs attention; with `focus` only that kind, all of it, scrolled into view. */
function AttentionList({ year, items, focus }: { year: number; items: AttentionView[]; focus?: AttentionKind }) {
  const navigate = useStore((s) => s.navigate);
  const [all, setAll] = useState(false);
  const [only, setOnly] = useState(focus);
  const section = useRef<HTMLElement>(null);
  const text = useT().pages.year;
  // Back keeps where the page was left.
  useEffect(() => {
    if (focus && useStore.getState().scroll === 0) section.current?.scrollIntoView({ block: "start" });
  }, [focus]);
  if (items.length === 0) return null;
  const kept = only ? items.filter((i) => i.kind === only) : items;
  const shown = all || only ? kept : kept.slice(0, ATTENTION_SHOWN);
  const showEverything = () => {
    setOnly(undefined);
    setAll(true);
  };
  return (
    <section ref={section} className="year-attention" aria-label={text.needsAttention}>
      <div className="year-heading-row">
        <h3 className="year-heading">{only ? text.headings[only] : text.needsAttention}</h3>
        {only && kept.length < items.length && (
          <button className="link-btn year-heading__more" onClick={showEverything}>
            {text.showAllAttention(items.length)}
          </button>
        )}
      </div>
      {shown.map((item, i) => {
        const { documentId, entryId } = item;
        return (
          <div key={i} className="year-line">
            <span className="year-dot year-dot--warn" />
            <span className="year-line__text">
              {item.title}
              <span className="add-doc__hint year-line__help">{item.detail}</span>
            </span>
            {documentId ? (
              <button className="btn btn--small" onClick={() => navigate({ page: "document", documentId, year })}>
                {item.kind === "draft" ? text.openDraft : text.open}
              </button>
            ) : entryId ? (
              <AttachButton year={year} entryId={entryId} />
            ) : item.kind === "changed_since_closing" ? null : item.lineId ? (
              <AssignLineButton year={year} lineId={item.lineId} title={item.title} />
            ) : (
              <button className="btn btn--small" onClick={() => startAddDocument()}>
                {text.attachPdf}
              </button>
            )}
          </div>
        );
      })}
      {!only && items.length > ATTENTION_SHOWN && (
        <button className="link-btn year-more" onClick={() => setAll((open) => !open)}>
          {all ? text.showFewer : text.showAll(items.length)}
        </button>
      )}
    </section>
  );
}

function MonthList({ year, months, open }: { year: number; months: MonthView[]; open: boolean }) {
  const text = useT().pages.year;
  if (months.length === 0) return <p className="add-doc__hint">{text.nothingCounts(year)}</p>;
  return (
    <>
      {months.map((month) => (
        <section key={month.label} className="kennzahl" aria-label={month.label}>
          <div className="kennzahl__head">
            <span className="kennzahl__name">{month.label}</span>
            <span className="year-row__amount">{month.total}</span>
          </div>
          {month.rows.map((row, i) => (
            // A document paid in several lines can show more than once in a month.
            <Row key={`${row.id}-${i}`} row={row} year={year} withAmount open={open} />
          ))}
        </section>
      ))}
    </>
  );
}

/** Which categories count as hidden while this view is open, per year and search: an entry added or deleted never
 *  moves a category between the lists (ADR 0028), but a changed choice of shown categories (the flag flips while the
 *  category stays empty) applies at once. */
function useHiddenAtStart(year: number, items: KennzahlView[]): Set<string> {
  const filter = useStore((s) => s.filter);
  // The previous search's view shows until this one loads; it decides nothing.
  const { isPlaceholderData } = useYearPage(year, filter);
  const scope = `${year}\n${filter}`;
  const [seen, setSeen] = useState({ scope, last: new Map<string, { hidden: boolean; empty: boolean }>(), hidden: new Set<string>() });
  if (isPlaceholderData) return new Set(items.filter((i) => i.hidden).map((i) => i.key));
  const base = seen.scope === scope ? seen : { scope, last: new Map<string, { hidden: boolean; empty: boolean }>(), hidden: new Set<string>() };
  const changed = items.filter((i) => {
    const last = base.last.get(i.key);
    return !last || last.hidden !== i.hidden || last.empty !== (i.rows.length === 0);
  });
  if (changed.length === 0) return base.hidden;
  const next = { scope, last: new Map(base.last), hidden: new Set(base.hidden) };
  for (const item of changed) {
    const last = base.last.get(item.key);
    const empty = item.rows.length === 0;
    const chosen = last !== undefined && last.empty && empty && last.hidden !== item.hidden;
    if (!last || chosen) {
      if (item.hidden) next.hidden.add(item.key);
      else next.hidden.delete(item.key);
    }
    next.last.set(item.key, { hidden: item.hidden, empty });
  }
  setSeen(next);
  return next.hidden;
}

/** The categories the owner records; hidden ones without entries wait behind "Show". */
function Categories({ year, items, open }: { year: number; items: KennzahlView[]; open: boolean }) {
  const [revealed, setRevealed] = useState(false);
  const text = useT().pages.year;
  const hiddenAtStart = useHiddenAtStart(year, items);
  const isHidden = (i: KennzahlView) => hiddenAtStart.has(i.key);
  const hidden = items.filter(isHidden);
  return (
    <>
      {items
        .filter((i) => !isHidden(i))
        .map((item) => (
          <Category key={item.key} item={item} year={year} open={open} />
        ))}
      {hidden.length > 0 && (
        <p className="add-doc__hint year-hidden">
          {text.hiddenCount(hidden.length)} ·{" "}
          <button className="link-btn" onClick={() => setRevealed((r) => !r)}>
            {revealed ? text.hideHidden : text.showHidden}
          </button>
        </p>
      )}
      {/* Below the note, so revealing them moves nothing that was already there (ADR 0028). */}
      {revealed && hidden.length > 0 && (
        <div className="year-hidden__list">
          {hidden.map((item) => (
            <Category key={item.key} item={item} year={year} open={open} />
          ))}
        </div>
      )}
    </>
  );
}

/** The Kennzahlen with a value to enter, under the L1 form's tabs and headings, in its order. */
function FinanzOnline({ year, items, filing, pauschaleNote }: { year: number; items: KennzahlView[]; filing: FilingTab[]; pauschaleNote: string | null }) {
  const byKey = new Map(items.map((item) => [item.key, item]));
  const text = useT().pages.year;
  return (
    <>
      {pauschaleNote && <p className="add-doc__hint year-pauschale">{pauschaleNote}</p>}
      {filing.length === 0 && <p className="add-doc__hint year-pauschale">{text.nothingToFile(year)}</p>}
      {filing.map((tab) => (
        <section key={tab.title} className="filing-tab" aria-label={tab.title}>
          <h3 className="filing-tab__title">
            {tab.step !== null && <span className="filing-tab__step">{text.formTab(tab.step)}</span>}
            {tab.title}
          </h3>
          {tab.groups.map((group) => (
            <section key={group.title} className="filing-group" aria-label={group.title || undefined}>
              {group.title && <h4 className="year-heading filing-group__title">{group.title}</h4>}
              {group.note && <p className="add-doc__hint filing-group__note">{group.note}</p>}
              {group.keys.map((key) => {
                const item = byKey.get(key);
                return item && <Kennzahl key={key} item={item} year={year} />;
              })}
            </section>
          ))}
        </section>
      ))}
    </>
  );
}

const YEAR_VIEWS: YearView[] = ["categories", "months", "finanzonline", "notes"];

export function YearPage({ year, attention, view: chosen }: { year: number; attention?: AttentionKind; view?: YearView }) {
  const filter = useStore((s) => s.filter);
  // A choice within the page: the route keeps it for Back and for returning from a document.
  const choose = (view: YearView) => useStore.getState().replaceRoute({ page: "year", year, attention, view });
  const { data, isError } = useYearPage(year, filter);
  const panelOpen = useSettings().data?.payslipPanel ?? false;
  const text = useT().pages.year;
  const navigate = useStore((s) => s.navigate);
  const { data: taxYears = [] } = useTaxYears();
  useYearKeys(
    year,
    taxYears.map((y) => y.year),
    (to) => navigate({ page: "year", year: to }),
  );
  useOptionDigits(YEAR_VIEWS.length, (i) => choose(YEAR_VIEWS[i]), !isError && data !== undefined);
  if (isError) return <EmptyPage title={text.missingTitle(year)} text={text.missingText} />;
  if (!data) return null;
  const open = data.state === "open";
  const view = chosen ?? (open ? "categories" : "finanzonline");
  const viewLabels = { categories: text.categories, months: text.months, finanzonline: text.finanzOnline, notes: text.notes };
  return (
    <div className="year-layout">
      {/* A closed year's notes are a PDF view that takes the height left below the hero. */}
      <div className={view === "notes" && !open ? "year-layout__main year-layout__main--fill scroller" : "year-layout__main scroller"}>
      <div className="year-page">
        <div className="year-hero">
          <div className="year-hero__main">
            <div className="add-doc__hint">
              {view === "finanzonline" ? text.totalFor(data.year, data.ruleset) : text.workCosts(data.year)}
              {!open && <span>{text.closed}</span>}
            </div>
            <div className="year-hero__total">{data.total}</div>
            {data.refundEstimate && (
              <div className="add-doc__hint year-hero__refund" title={data.refundEstimate.basis}>
                {data.refundEstimate.line}
              </div>
            )}
          </div>
          <div className="year-hero__progress">
            <div className="year-bar">
              <span style={{ width: `${data.progressPercent}%` }} />
            </div>
            <div className="add-doc__hint">{data.progress}</div>
          </div>
          <YearMenu year={data.year} archived={data.archived} closed={!open} />
        </div>

        {open && data.questions.length > 0 && (
          <section aria-label={text.yourYear}>
            <h3 className="year-heading">{text.yourYear}</h3>
            {data.questions.map((q) => (
              <QuestionRow key={q.id} year={data.year} question={q} />
            ))}
          </section>
        )}

        <AttentionList key={attention ?? "all"} year={data.year} items={data.attention} focus={attention} />

        <SegmentedControl label={text.show} options={YEAR_VIEWS} labels={viewLabels} titles={optionKeyTitles(YEAR_VIEWS, viewLabels)} value={view} onChange={choose} className="year-switch" />

        {view === "categories" && <Categories year={data.year} items={data.kennzahlen} open={open} />}
        {view === "months" && <MonthList year={data.year} months={data.months} open={open} />}
        {view === "finanzonline" && <FinanzOnline year={data.year} items={data.kennzahlen} filing={data.filing} pauschaleNote={data.pauschaleNote} />}
        {view === "notes" && <YearNotesView year={data.year} />}
      </div>
      </div>
      {panelOpen && <PayslipPanel year={data.year} />}
    </div>
  );
}
