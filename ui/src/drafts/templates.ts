// Starting points for the usual writings of a Moroccan practice. Each line of a
// template is one block:
//   "# "  title, centred        "## " section heading
//   "^ "  centred paragraph     "> "  paragraph at the end side (date, signature)
//   "- "  paragraph at the start side, not justified
//   other lines: justified paragraph
// **…** is bold, {{name}} is filled from the matter; what is unknown becomes «……»
// for the lawyer to complete. These are drafting aids, not legal advice: the lawyer
// reviews every word.

import type { Lang } from "../i18n";
import type { Block, Body, Run } from "./model";

export type TemplateId = "opening" | "reply" | "appeal" | "notice" | "request" | "blank";

export interface Template { id: TemplateId; name: string; about: string; lines: string[] }

export const BLANK = "……";

const ar: Template[] = [
  {
    id: "opening", name: "مقال افتتاحي", about: "لرفع دعوى أمام المحكمة: الأطراف، الوقائع، القانون، والطلبات.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ إلى السيد رئيس {{court}}",
      "# مقال افتتاحي",
      "## لفائدة:",
      "{{client}}، {{client_identity}}، العنوان: {{client_address}}.",
      "ينوب عنه ذ. {{lawyer}}، المحامي بهيئة {{bar}}، الجاعل محل المخابرة معه بمكتبه.",
      "## ضد:",
      "{{adverse}}، العنوان: {{adverse_address}}.",
      "^ **السيد الرئيس المحترم،**",
      "يتشرف العارض بأن يعرض على سيادتكم ما يلي:",
      "## في الوقائع",
      BLANK,
      "## في القانون",
      BLANK,
      "## لهذه الأسباب",
      "يلتمس العارض من المحكمة الموقرة:",
      "**في الشكل:** قبول المقال لاستيفائه كافة الشروط الشكلية المتطلبة قانوناً.",
      "**في الموضوع:** " + BLANK,
      "وتحميل المدعى عليه الصائر.",
      "^ وتفضلوا بقبول فائق التقدير والاحترام.",
      "> حرر ب{{city}} في {{today}}",
      "> عن العارض: ذ. {{lawyer}}",
      "## المرفقات:",
      "- " + BLANK,
    ],
  },
  {
    id: "reply", name: "مذكرة جوابية", about: "للجواب على مقال الخصم في ملف جارٍ: في الشكل ثم في الموضوع.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ إلى السيد رئيس {{court}}",
      "# مذكرة جوابية",
      "- **ملف عدد:** {{file_no}}",
      "- **جلسة:** {{hearing}}",
      "## لفائدة:",
      "{{client}}، {{client_identity}}، العنوان: {{client_address}}.",
      "ينوب عنه ذ. {{lawyer}}، المحامي بهيئة {{bar}}.",
      "## ضد:",
      "{{adverse}}، العنوان: {{adverse_address}}.",
      "^ **السيد الرئيس المحترم،**",
      "جواباً على المقال المدلى به من طرف المدعي، يتشرف العارض بأن يدلي بما يلي:",
      "## في الشكل",
      BLANK,
      "## في الموضوع",
      BLANK,
      "## لهذه الأسباب",
      "يلتمس العارض من المحكمة الموقرة:",
      "**في الشكل:** " + BLANK,
      "**في الموضوع:** الحكم برفض الطلب، وتحميل رافعه الصائر.",
      "^ وتفضلوا بقبول فائق التقدير والاحترام.",
      "> حرر ب{{city}} في {{today}}",
      "> عن العارض: ذ. {{lawyer}}",
    ],
  },
  {
    id: "appeal", name: "مقال استئنافي", about: "لاستئناف حكم ابتدائي أمام محكمة الاستئناف.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ إلى السيد الرئيس الأول لمحكمة الاستئناف ب" + BLANK,
      "# مقال استئنافي",
      "## لفائدة المستأنف:",
      "{{client}}، {{client_identity}}، العنوان: {{client_address}}.",
      "ينوب عنه ذ. {{lawyer}}، المحامي بهيئة {{bar}}.",
      "## ضد المستأنف عليه:",
      "{{adverse}}، العنوان: {{adverse_address}}.",
      "**الحكم المستأنف:** الحكم الصادر عن {{court}} بتاريخ " + BLANK + " في الملف عدد {{file_no}}، والقاضي ب" + BLANK + ".",
      "^ **السيد الرئيس الأول المحترم،**",
      "يتشرف العارض بأن يستأنف الحكم المشار إليه أعلاه للأسباب التالية:",
      "## في الشكل",
      "حيث إن الاستئناف قُدّم داخل الأجل القانوني ومستوفٍ لشروطه الشكلية، مما يتعين معه قبوله شكلاً.",
      "## في الموضوع",
      BLANK,
      "## لهذه الأسباب",
      "يلتمس العارض من المحكمة الموقرة:",
      "**في الشكل:** قبول الاستئناف.",
      "**في الموضوع:** إلغاء الحكم المستأنف، والحكم من جديد ب" + BLANK + "، وتحميل المستأنف عليه الصائر.",
      "^ وتفضلوا بقبول فائق التقدير والاحترام.",
      "> حرر ب{{city}} في {{today}}",
      "> عن المستأنف: ذ. {{lawyer}}",
      "## المرفقات:",
      "- نسخة من الحكم المستأنف.",
    ],
  },
  {
    id: "notice", name: "إنذار", about: "رسالة إنذار للخصم قبل اللجوء إلى القضاء.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "> {{city}} في {{today}}",
      "- **إلى:** {{adverse}}",
      "- **العنوان:** {{adverse_address}}",
      "# إنذار",
      "- **الموضوع:** " + BLANK,
      "سيدي،",
      "بصفتي محامي {{client}}، وبناءً على تعليماته، أنذركم بموجب هذه الرسالة ب" + BLANK + " داخل أجل " + BLANK + " من تاريخ توصلكم بها.",
      "وفي حالة عدم الاستجابة داخل الأجل المذكور، سيضطر موكلي إلى سلوك المساطر القانونية اللازمة لحماية حقوقه، مع تحميلكم كافة المصاريف المترتبة عن ذلك.",
      "وتقبلوا عبارات التقدير.",
      "> ذ. {{lawyer}}",
    ],
  },
  {
    id: "request", name: "طلب", about: "طلب إلى رئيس المحكمة: تأجيل، نسخة حكم، إدخال طرف…",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ إلى السيد رئيس {{court}}",
      "# طلب " + BLANK,
      "- **ملف عدد:** {{file_no}}",
      "## لفائدة:",
      "{{client}}، ينوب عنه ذ. {{lawyer}}، المحامي بهيئة {{bar}}.",
      "^ **السيد الرئيس المحترم،**",
      "يتشرف العارض بأن يلتمس من سيادتكم " + BLANK,
      "^ وتفضلوا بقبول فائق التقدير والاحترام.",
      "> حرر ب{{city}} في {{today}}",
      "> ذ. {{lawyer}}",
    ],
  },
  { id: "blank", name: "صفحة فارغة", about: "ابدؤوا من صفحة بيضاء بترويسة المكتب.", lines: ["- **{{firm}}**", "- {{lawyer_line}}", "# " + BLANK, ""] },
];

const fr: Template[] = [
  {
    id: "opening", name: "Requête introductive d'instance", about: "Pour saisir le tribunal : parties, faits, droit et demandes.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ À Monsieur le Président du {{court}}",
      "# Requête introductive d'instance",
      "## POUR :",
      "{{client}}, {{client_identity}}, demeurant à {{client_address}}.",
      "Ayant pour avocat Me {{lawyer}}, avocat au barreau de {{bar}}, en le cabinet duquel domicile est élu.",
      "## CONTRE :",
      "{{adverse}}, demeurant à {{adverse_address}}.",
      "^ **Monsieur le Président,**",
      "Le requérant a l'honneur de vous exposer ce qui suit :",
      "## EN FAIT",
      BLANK,
      "## EN DROIT",
      BLANK,
      "## PAR CES MOTIFS",
      "Le requérant prie le Tribunal de bien vouloir :",
      "**En la forme :** déclarer la présente requête recevable.",
      "**Au fond :** " + BLANK,
      "Condamner le défendeur aux dépens.",
      "^ Sous toutes réserves.",
      "> Fait à {{city}}, le {{today}}",
      "> Pour le requérant : Me {{lawyer}}",
      "## Pièces jointes :",
      "- " + BLANK,
    ],
  },
  {
    id: "reply", name: "Mémoire en réponse", about: "Pour répondre à la requête adverse : en la forme, puis au fond.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ À Monsieur le Président du {{court}}",
      "# Mémoire en réponse",
      "- **Dossier n° :** {{file_no}}",
      "- **Audience du :** {{hearing}}",
      "## POUR :",
      "{{client}}, {{client_identity}}, demeurant à {{client_address}}.",
      "Ayant pour avocat Me {{lawyer}}, avocat au barreau de {{bar}}.",
      "## CONTRE :",
      "{{adverse}}, demeurant à {{adverse_address}}.",
      "^ **Monsieur le Président,**",
      "En réponse à la requête du demandeur, le concluant a l'honneur d'exposer ce qui suit :",
      "## EN LA FORME",
      BLANK,
      "## AU FOND",
      BLANK,
      "## PAR CES MOTIFS",
      "Le concluant prie le Tribunal de bien vouloir :",
      "**En la forme :** " + BLANK,
      "**Au fond :** débouter le demandeur de l'ensemble de ses demandes et le condamner aux dépens.",
      "^ Sous toutes réserves.",
      "> Fait à {{city}}, le {{today}}",
      "> Pour le concluant : Me {{lawyer}}",
    ],
  },
  {
    id: "appeal", name: "Requête d'appel", about: "Pour faire appel d'un jugement de première instance.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ À Monsieur le Premier Président de la Cour d'appel de " + BLANK,
      "# Requête d'appel",
      "## POUR L'APPELANT :",
      "{{client}}, {{client_identity}}, demeurant à {{client_address}}.",
      "Ayant pour avocat Me {{lawyer}}, avocat au barreau de {{bar}}.",
      "## CONTRE L'INTIMÉ :",
      "{{adverse}}, demeurant à {{adverse_address}}.",
      "**Jugement attaqué :** jugement rendu par le {{court}} le " + BLANK + ", dossier n° {{file_no}}, ayant " + BLANK + ".",
      "^ **Monsieur le Premier Président,**",
      "L'appelant a l'honneur d'interjeter appel du jugement susvisé pour les motifs suivants :",
      "## EN LA FORME",
      "Le présent appel, formé dans le délai légal et dans les formes requises, est recevable.",
      "## AU FOND",
      BLANK,
      "## PAR CES MOTIFS",
      "L'appelant prie la Cour de bien vouloir :",
      "**En la forme :** recevoir l'appel.",
      "**Au fond :** infirmer le jugement entrepris et, statuant à nouveau, " + BLANK + " ; condamner l'intimé aux dépens.",
      "^ Sous toutes réserves.",
      "> Fait à {{city}}, le {{today}}",
      "> Pour l'appelant : Me {{lawyer}}",
      "## Pièces jointes :",
      "- Copie du jugement attaqué.",
    ],
  },
  {
    id: "notice", name: "Mise en demeure", about: "Lettre à la partie adverse avant toute action en justice.",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "> {{city}}, le {{today}}",
      "- **À :** {{adverse}}",
      "- **Adresse :** {{adverse_address}}",
      "# Mise en demeure",
      "- **Objet :** " + BLANK,
      "Madame, Monsieur,",
      "En ma qualité d'avocat de {{client}}, et sur ses instructions, je vous mets en demeure par la présente de " + BLANK + " dans un délai de " + BLANK + " à compter de sa réception.",
      "À défaut, mon client se verra contraint d'engager toute procédure utile à la défense de ses droits, les frais en résultant restant à votre charge.",
      "Veuillez agréer, Madame, Monsieur, l'expression de mes salutations distinguées.",
      "> Me {{lawyer}}",
    ],
  },
  {
    id: "request", name: "Requête", about: "Demande au président : renvoi, copie de jugement, intervention…",
    lines: [
      "- **{{firm}}**",
      "- {{lawyer_line}}",
      "^ À Monsieur le Président du {{court}}",
      "# Requête " + BLANK,
      "- **Dossier n° :** {{file_no}}",
      "## POUR :",
      "{{client}}, ayant pour avocat Me {{lawyer}}, avocat au barreau de {{bar}}.",
      "^ **Monsieur le Président,**",
      "Le requérant a l'honneur de solliciter de votre haute bienveillance " + BLANK,
      "^ Sous toutes réserves.",
      "> Fait à {{city}}, le {{today}}",
      "> Me {{lawyer}}",
    ],
  },
  { id: "blank", name: "Page vierge", about: "Partir d'une page blanche avec l'en-tête du cabinet.", lines: ["- **{{firm}}**", "- {{lawyer_line}}", "# " + BLANK, ""] },
];

export const TEMPLATES: Record<Lang, Template[]> = { ar, fr };

function runsOf(text: string): Run[] {
  const runs: Run[] = [];
  text.split("**").forEach((part, i) => {
    if (part) runs.push(i % 2 === 1 ? { t: part, b: true } : { t: part });
  });
  return runs;
}

function lineBlock(line: string): Block {
  const take = (p: string) => line.startsWith(p) ? line.slice(p.length) : null;
  let rest: string | null;
  if ((rest = take("## ")) !== null) return { k: "h2", a: "start", r: runsOf(rest) };
  if ((rest = take("# ")) !== null) return { k: "h1", a: "center", r: runsOf(rest) };
  if ((rest = take("^ ")) !== null) return { k: "p", a: "center", r: runsOf(rest) };
  if ((rest = take("> ")) !== null) return { k: "p", a: "end", r: runsOf(rest) };
  if ((rest = take("- ")) !== null) return { k: "p", a: "start", r: runsOf(rest) };
  return { k: "p", a: "justify", r: runsOf(line) };
}

/** The template's body with the matter's details filled in. */
export function buildBody(template: Template, vars: Record<string, string | undefined>): Body {
  const fill = (s: string) => s.replace(/\{\{(\w+)\}\}/g, (_, k: string) => vars[k]?.trim() || BLANK);
  return { v: 1, blocks: template.lines.map((l) => lineBlock(fill(l))) };
}
