import { useQuery } from "@tanstack/react-query";
import { api, type RuleForm } from "../api";

/** The rules that sort statement lines (Settings → Rules); the tax rules files are `RULES_KEY`. */
export const LINE_RULES_KEY = ["line-rules"] as const;

export const useLineRules = () => useQuery({ queryKey: LINE_RULES_KEY, queryFn: api.rulesView });

/** What a rule like `form` would match now. Under `LINE_RULES_KEY`, so it goes stale with the rules list;
 *  the last answer stays while the next loads. */
export const useRulePreview = (form: RuleForm) =>
  useQuery({ queryKey: [...LINE_RULES_KEY, "preview", form], queryFn: () => api.rulePreview(form), placeholderData: (previous) => previous });
