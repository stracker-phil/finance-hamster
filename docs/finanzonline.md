# FinanzOnline: the L1 form

How FinanzOnline asks for the Arbeitnehmerveranlagung (form L1), as of the 2025 return. Hamster's FinanzOnline
view and the report's cover follow this structure (`src-tauri/src/year/form.rs`, ADR 0114). Names are
FinanzOnline's own and stay German.

## Flow

The return is a row of tabs, filled left to right; each ends with "Speichern und weiter", and a saved tab
shows a check mark. Fields left empty are not sent. The last tab sums everything up and sends the return.

| # | Tab | Asks for | Hamster |
|---|-----|----------|---------|
| 1 | Persönliche Daten | Name, address and Steuernummer (read-only), the domestic IBAN, consent to electronic delivery, e-mail notification, e-mail, phone | nothing |
| 2 | Allgemeine Daten | Number of paying employers, the Lohnzettel on file, family credits, Freibetragsbescheid | the L16 as the payslip, not entered here |
| 3 | Pendlerpauschale/-euro, Werbungskosten | Commuting allowance and every Werbungskosten Kennzahl | all built-in items |
| 4 | Außergewöhnliche Belastungen | Extraordinary burdens with and without Selbstbehalt | none built in |
| 5 | Außergewöhnliche Belastungen bei Behinderung | Disability allowances, own and partner's | none built in |
| 6 | Sonderausgaben | Tax advice, annuities; transmitted donations and contributions are shown read-only | none built in |
| 7 | Kinder | Per child: data, Familienbonus Plus, maintenance, burdens | none |
| 8 | International | Residence, foreign income, Progressionsvorbehalt, Start-Up participation | none built in |
| 9 | Zusammenfassung | Every filled field per tab, "Vorberechnung", the declaration and "Erklärung senden" | the order to check against |

## Tab 2: Allgemeine Daten

- **Anzahl (inländischer) Arbeitgeber\*in /pensionsauszahlender Stellen**: the number of paying employers
  (0 without pay), then a read-only table of the Lohnzettel on file (period, type, employer, amount).
  KZ 725: tax-free income from international agreements (UNO, UNIDO).
- **Alleinverdienerabsetzbetrag / Alleinerzieherabsetzbetrag**: two checkboxes and the number of children.
- **Kindermehrbetrag**, **Erhöhter Pensionistenabsetzbetrag**, **Mehrkindzuschlag**: checkboxes.
- **Freibetragsbescheid**: a checkbox; KZ 449 for a lower amount.

## Tab 3: Pendlerpauschale/-euro, Werbungskosten

In this order:

1. **Pendlerpauschale / Pendlereuro**: only when the employer hasn't counted it in the right amount; both
   from the BMF Pendlerrechner.
   - KZ 718 Pendlerpauschale, the full year's amount
   - KZ 916 Pendlereuro (a tax credit)
2. **Werbungskosten ohne Anrechnung auf das Werbungskostenpauschale**: counted on top of the €132
   Pauschale. The Telearbeitspauschale comes from the Lohnzettel and is never entered.
   - KZ 717 union and professional dues, unless the employer already counted them
   - KZ 158 ergonomic furniture for telework (at least 26 telework days; the year's full spending, never
     together with KZ 159)
   - KZ 274 contributions for a marginal job or co-insured relatives, and self-paid social insurance
3. **Werbungskosten mit Anrechnung auf das Werbungskostenpauschale**: they replace the Pauschale once
   higher. A text field asks first for the exact occupation (a job title, not "Angestellte").
   - KZ 169 digital work equipment, without the telework reduction (above €1,000 only the year's
     depreciation)
   - KZ 719 other work equipment (same depreciation rule)
   - KZ 720 professional literature
   - KZ 721 work travel
   - KZ 722 training and retraining
   - KZ 300 family trips home
   - KZ 723 double household
   - KZ 159 home office room (only as the centre of all work; never together with KZ 158)
   - KZ 724 other Werbungskosten not covered above
4. **Berufsgruppenpauschale**: up to two occupation groups, each with period (TTMM) and the employer's
   reimbursements (KZ 437, KZ 438).

## Tab 4: Außergewöhnliche Belastungen

- A checkbox that the partner's income stayed below the limit (lowers the Selbstbehalt).
- **Mit Selbstbehalt** (net of reimbursements): KZ 730 illness, KZ 731 funeral, KZ 734 cure, KZ 735 other.
- **Ohne Selbstbehalt**: KZ 475 disaster damage.

## Tab 5: Außergewöhnliche Belastungen bei Behinderung

The same block twice, own and partner's: degree of disability, diet allowances (checkboxes), care allowance
months, car allowance, KZ 435/436 taxi costs, KZ 476/417 aids and treatment, KZ 439/418 actual costs instead of
the allowances. Then the Opferausweis checkbox.

## Tab 6: Sonderausgaben

- KZ 460 tax advice paid to licensed advisers, unless business expenses or Werbungskosten
- KZ 280 annuities and permanent burdens
- A read-only list of transmitted Sonderausgaben (donations, church and insurance contributions); deviations
  go on the folded page "Besondere Sonderausgaben".

## Tab 7: Kinder

One child per "Neues Kind": name, social security number or birth date, residence state; Familienbonus Plus
(half or full, by who gets the Familienbeihilfe and who pays maintenance); Unterhaltsabsetzbetrag; the child's
extraordinary burdens and disability; employer childcare subsidy to tax after the fact.

## Tab 8: International

- **Angaben zum Wohnsitz**: with residence in Austria, items a) to g) (cross-border commuter, foreign employer
  without Austrian payroll tax, diplomatic staff, foreign pension, third-party income, credit method,
  income exempt with Progressionsvorbehalt); without residence, items a) to d). An employer abroad that
  withholds Austrian payroll tax and files an L16 is none of these.
- Residence state, certificate of residence, and "Ich beziehe ausländische Einkünfte", only when the
  residence state isn't Austria.
- **Einkünfte aus nichtselbständiger Arbeit, für die Österreich das Besteuerungsrecht zusteht**: KZ 359, 183,
  377 (without L17); KZ 187, 154, 544 (with L17); per Lohnzettel type 24 the working state, Werbungskosten and
  foreign tax.
- **Entlastung von der Auslandssteuer**: three checkboxes, KZ 775.
- **Progressionsvorbehalt bei Auslandseinkünften**: KZ 453, 184 (with a yes/no), 493, 791.
- **Antrag auf Veranlagung bei beschränkter Steuerpflicht** and **Antrag auf unbeschränkte Steuerpflicht**:
  checkboxes and amounts from form E 9.
- **Start-Up-Mitarbeiterbeteiligung**: KZ 188 and a checkbox.

## Tab 9: Zusammenfassung

Every filled field grouped by tab, each with "Bearbeiten"; "Vorberechnung" (on screen) and "Vorberechnung mit
Berechnungsblatt" (sent to the inbox later); the declaration that the data are true and complete; "Erklärung
senden".

## Attachments

The L1 form takes no attachments. Documents the tax office asks for go separately: as an answer to its
Ergänzungsersuchen when it sent one, otherwise as a Sonstiges Anbringen under Eingaben, which accepts PDFs.
