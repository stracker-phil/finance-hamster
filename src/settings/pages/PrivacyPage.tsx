import { useState } from "react";
import { Group, NumberField, Row, Switch } from "@burrow/ui";
import { api } from "../../api";
import { Icon } from "../../components/icons";
import { useT } from "../../i18n";
import { useBackupIncluded } from "../../queries/app";
import { useDeletions } from "../../queries/documents";
import { useLastFileCheck } from "../../queries/integrity";
import { useDataFolder, useSettings, useUpdateSettings } from "../../queries/settings";
import { refusalOf } from "../../lib/fieldSave";
import { showError } from "../../lib/undoToast";

const showDataFolder = () => {
  api.showDataFolder().catch(showError);
};

const showUsageLog = () => {
  api.runCommand("app:usage-log").catch(showError);
};

/** The usage log (ADR 0123): on by default, off records nothing. */
function UsageLog({ recording }: { recording: boolean }) {
  const text = useT().settings.privacy;
  const { mutate } = useUpdateSettings();
  return (
    <Group title={text.usage} anchor="usage">
      <Switch
        label={text.recordUsage}
        description={text.recordUsageDescription}
        anchor="record-usage"
        checked={recording}
        onChange={(recordUsage) => mutate({ recordUsage })}
      />
      <Row label={text.showUsageLog} anchor="usage-log">
        <button className="btn btn--small" onClick={showUsageLog}>
          {text.showUsageLog}
        </button>
      </Row>
    </Group>
  );
}

/** Verify files: compares every stored PDF with its checksum; the last run shows under it. */
function VerifyFiles() {
  const { data: check } = useLastFileCheck();
  const [busy, setBusy] = useState(false);
  const text = useT().settings.privacy;
  const verify = () => {
    setBusy(true);
    api
      .filesVerify()
      .catch(showError)
      .finally(() => setBusy(false));
  };
  const last = !check
    ? text.notRun
    : check.problems.length === 0
      ? text.allMatch(check.day, check.checked)
      : text.someProblems(check.day, check.problems.length, check.checked);
  return (
    <Group title={text.checking} anchor="checking">
      <Row label={text.verify} anchor="verify-files" description={text.verifyDescription(last)}>
        <button className="btn btn--small" disabled={busy} onClick={verify}>
          {text.verifyButton}
        </button>
      </Row>
      {check?.problems.map((p) => (
        <Row key={p.file} label={p.what} description={<span className="mono">{p.file}</span>}>
          <span className="settings-value settings-value--problem">{p.trouble === "missing" ? text.missing : text.changed}</span>
        </Row>
      ))}
    </Group>
  );
}

export function PrivacyPage() {
  const { data: folder } = useDataFolder();
  const { data: settings } = useSettings();
  const { data: deletions } = useDeletions();
  const { data: backup } = useBackupIncluded();
  const { privacy: text, common, fields } = useT().settings;
  return (
    <>
      <Group title={text.dataFolder} anchor="data-folder">
        <Row label={text.location} description={<span className="mono">{folder ?? ""}</span>}>
          <button className="btn btn--small" onClick={showDataFolder}>
            {common.showInFinder}
          </button>
        </Row>
        <Row label={text.documents} description={text.documentsDescription} />
        <Row label={text.decisions} description={text.decisionsDescription} />
        <Row label={text.taxRules} description={text.taxRulesDescription} />
      </Group>
      <VerifyFiles />
      <Group title={text.archive} anchor="archive">
        <NumberField
          label={text.archiveDays}
          description={text.archiveDaysDescription}
          value={settings?.archiveDays ?? 7}
          min={1}
          onCommit={(archiveDays) => refusalOf(api.updateSettings({ archiveDays }))}
          texts={fields}
        />
      </Group>
      <Group title={text.deletionLog} anchor="deletion-log">
        {deletions?.length === 0 && <Row label={text.nothingDeleted} description={text.nothingDeletedDescription} />}
        {deletions?.map((d, i) => (
          <Row key={i} label={d.title} description={`${d.file} · ${d.dates} · ${d.reason}`} />
        ))}
      </Group>
      <Group title={text.backup} anchor="backup">
        <Row label={text.timeMachine} description={backup === true ? text.includedDescription : backup === false ? text.excludedDescription : text.unknownDescription}>
          <span className={backup ? "settings-value settings-value--ok" : "settings-value"}>
            {backup && <Icon name="check" size={14} strokeWidth={2.4} />}
            {backup === true ? text.included : backup === false ? text.excluded : text.unknown}
          </span>
        </Row>
      </Group>
      <UsageLog recording={settings?.recordUsage ?? true} />
      <Group title={text.network} anchor="network">
        <Row label={text.internet} description={text.internetDescription}>
          <span className="settings-value settings-value--ok">
            <Icon name="check" size={14} strokeWidth={2.4} />
            {text.ecbOnly}
          </span>
        </Row>
      </Group>
    </>
  );
}
