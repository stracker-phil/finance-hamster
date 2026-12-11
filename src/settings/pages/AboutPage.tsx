import { AboutPage as BurrowAboutPage, DataFolderRow, LogFolderRow, Row } from "@burrow/ui";
import { api } from "../../api";
import { useT } from "../../i18n";
import { useAppInfo } from "../../queries/app";
import { showError } from "../../lib/undoToast";

const run = (id: string) => () => void api.runCommand(id).catch(showError);

/** The official name; the same in both languages. */
const FULL_NAME = "Finance Hamster";

export function AboutPage() {
  const { data } = useAppInfo();
  const text = useT().settings.about;
  return (
    <BurrowAboutPage name={FULL_NAME} version={data?.version ?? ""} texts={text}>
      <Row label={text.purpose} description={text.purposeDescription} />
      <DataFolderRow anchor="about-data-folder" description={text.dataDescription} onShow={run("app:data")} texts={text} />
      <LogFolderRow anchor="about-log-folder" appName="Hamster" onOpen={run("app:logs")} texts={text} />
    </BurrowAboutPage>
  );
}
