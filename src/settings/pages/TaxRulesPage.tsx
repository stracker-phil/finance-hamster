import { DrillRow, Group, Row, Switch, TextField, toast } from "@burrow/ui";
import { api, type RulesYear } from "../../api";
import { t, useT } from "../../i18n";
import { showError, undoToast } from "../../lib/undoToast";
import { useRulesOverview } from "../../queries/taxYears";
import { useSettings, useUpdateSettings } from "../../queries/settings";
import { refusalOf } from "../../lib/fieldSave";
import { confirm } from "../../components/ConfirmSheet";

/** The line under a year: where its rules come from, its state, and anything built-in it doesn't use. */
export function describeYear(year: RulesYear): string {
  const text = t().settings.taxRules;
  const parts = [year.source === "own" ? text.own(year.basedOn) : text.builtin(year.ruleset), year.state === "open" ? text.open : text.closed];
  if (year.builtinNewer && year.problems.length > 0) parts.push(text.cantTakeOn(year.builtinNewer, year.problems[0]));
  else if (year.builtinNewer) parts.push(text.newer(year.builtinNewer));
  if (year.unverified > 0) parts.push(text.unverified(year.unverified));
  return parts.join(" · ");
}

async function startNext(year: number, builtin: boolean) {
  const text = t().settings.taxRules;
  const from = year - 1;
  const confirmed = await confirm({ title: text.start(year), text: builtin ? text.startBuiltin : text.startCopy(from), action: text.startAction });
  if (confirmed) api.rulesStartNext().then(undoToast).catch(showError);
}

/** Asks for a rules file, says what importing it would do, and imports it once confirmed. */
async function importRules() {
  const text = t().settings.taxRules;
  try {
    const found = await api.rulesImportChoose();
    if (!found) return;
    if (found.year === null || found.problems.length > 0) return toast("error", text.importProblems(found.problems));
    if (found.replaces && found.changes.length === 0) return toast("info", text.importSame(found.year));
    const message = found.replaces ? text.importReplaces(found.year, found.changes) : text.importStarts(found.year);
    const confirmed = await confirm({ title: text.importConfirm(found.year), text: message, action: text.importAction });
    if (confirmed) undoToast(await api.rulesImport(found.text));
  } catch (e) {
    showError(e);
  }
}

/** The owner's name and tax number for the report's cover; profile settings, empty by default. */
function ReportIdentity() {
  const { data: settings } = useSettings();
  const text = useT().settings.taxRules;
  return (
    <Group title={text.report} anchor="report-identity">
      <TextField
        label={text.reportName}
        description={text.reportNameDescription}
        value={settings?.reportName ?? ""}
        onCommit={(reportName) => refusalOf(api.updateSettings({ reportName }))}
      />
      <TextField
        label={text.taxNumber}
        description={text.taxNumberDescription}
        value={settings?.taxNumber ?? ""}
        placeholder="12 345/6789"
        onCommit={(taxNumber) => refusalOf(api.updateSettings({ taxNumber }))}
      />
      <TextField
        label={text.svNumber}
        description={text.svNumberDescription}
        value={settings?.svNumber ?? ""}
        placeholder="1234 010180"
        onCommit={(svNumber) => refusalOf(api.updateSettings({ svNumber }))}
      />
    </Group>
  );
}

/** Whether the tax year asks for home office days; a profile whose job has none turns it off (ADR 0112). */
function HomeOffice() {
  const { data: settings } = useSettings();
  const { mutate } = useUpdateSettings();
  const text = useT().settings.taxRules;
  return (
    <Group title={text.questions} anchor="questions">
      <Switch
        label={text.homeOffice}
        description={text.homeOfficeDescription}
        anchor="home-office"
        checked={settings?.homeOffice ?? true}
        onChange={(homeOffice) => mutate({ homeOffice })}
      />
    </Group>
  );
}

/** Settings → Tax Rules: Start for the next year above the years, newest first, so they read in order; each year
 *  opens one level down. Import takes a rules file for any year. */
export function TaxRulesPage() {
  const { data } = useRulesOverview();
  const text = useT().settings.taxRules;
  const next = data?.nextYear;
  return (
    <>
      <Group title={text.years} anchor="tax-years">
        {next !== undefined && next !== null && (
          <Row label={text.start(next)} description={data?.nextIsBuiltin ? text.startBuiltin : text.startCopy(next - 1)} anchor="start-year">
            <button className="btn btn--small" onClick={() => void startNext(next, data?.nextIsBuiltin ?? false)}>
              {text.startButton}
            </button>
          </Row>
        )}
        {data?.years.map((year) => (
          <DrillRow key={year.year} label={String(year.year)} description={describeYear(year)} target={`taxrules/${year.year}`} />
        ))}
      </Group>
      <Group>
        <Row label={text.importTitle} description={text.importDescription} anchor="import-rules">
          <button className="btn btn--small" onClick={() => void importRules()}>
            {text.importButton}
          </button>
        </Row>
      </Group>
      <HomeOffice />
      <ReportIdentity />
    </>
  );
}
