// Builds the Mizan website into dist/: Arabic at /, French at /fr/, with search-engine
// tags, structured data, sitemap and robots. No dependencies: `node build.mjs`.
// Settings (domain, download link, contact) in site.config.json.
import { cpSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const cfg = JSON.parse(readFileSync(join(here, "site.config.json"), "utf8"));
const out = join(here, "dist");
const origin = cfg.domain ? `https://${cfg.domain.replace(/^https?:\/\//, "").replace(/\/$/, "")}` : "";
if (!origin) console.warn("site.config.json: no domain yet, so canonical, hreflang and sitemap URLs are relative.");
const abs = (path) => `${origin}${path}`;
const esc = (s) => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
const wa = cfg.whatsapp ? `https://wa.me/${cfg.whatsapp.replace(/\D/g, "")}` : "";
const contactHref = wa || (cfg.email ? `mailto:${cfg.email}` : "");
const I = "⁨", P = "⁩"; // keep Latin words in Arabic text (and the reverse) in their own direction

const icon = {
  download: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3v12m0 0l-5-5m5 5l5-5M4 21h16"/></svg>',
  whatsapp: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 2a10 10 0 0 0-8.6 15.1L2 22l5-1.3A10 10 0 1 0 12 2zm0 18.2a8.2 8.2 0 0 1-4.2-1.2l-.3-.2-3 .8.8-2.9-.2-.3A8.2 8.2 0 1 1 12 20.2zm4.5-6.1c-.2-.1-1.5-.7-1.7-.8-.2-.1-.4-.1-.6.1l-.8 1c-.1.2-.3.2-.5.1a6.7 6.7 0 0 1-3.3-2.9c-.3-.4.2-.4.7-1.4.1-.2 0-.3 0-.4l-.8-1.8c-.2-.5-.4-.4-.6-.4h-.5a1 1 0 0 0-.7.3 3 3 0 0 0-.9 2.2c0 1.3.9 2.6 1.1 2.8.1.2 1.9 2.9 4.6 4 1.7.7 2.4.8 3.2.6.5-.1 1.5-.6 1.8-1.2.2-.6.2-1.1.1-1.2l-.5-.3z"/></svg>',
  share: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 12v7a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-7M16 6l-4-4-4 4M12 2v14"/></svg>',
  shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6z"/></svg>',
  wifi: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2 2l20 20M8.5 16.4a5 5 0 0 1 7 0M5 12.9a10 10 0 0 1 5.2-2.7M19 12.9a10 10 0 0 0-2.4-1.6M12 20h.01"/></svg>',
  calendar: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/></svg>',
};

const t = {
  ar: {
    path: "/", dir: "rtl", other: { lang: "fr", label: "Français", path: "/fr/" }, name: "ميزان",
    title: "ميزان — برنامج تدبير مكتب المحاماة بالمغرب، يعمل بدون إنترنت",
    description: "ميزان برنامج لتدبير مكاتب المحاماة بالمغرب: الموكلون والملفات، الجلسات والآجال، تعارض المصالح، الوثائق والنسخ الاحتياطية. بالعربية والفرنسية، مشفر، ويعمل على حاسوبكم بدون إنترنت. جربوه 30 يوماً مجاناً.",
    nav: [["#how", "كيف يعمل"], ["#features", "المزايا"], ["#compare", "لماذا ميزان"], ["#plans", "الاشتراك"], ["#security", "الأمان"], ["#faq", "أسئلة"]],
    download: "تحميل ميزان مجاناً", downloadShort: "تحميل", note: "30 يوماً مجاناً · بدون بطاقة بنكية · Windows 10 و 11",
    noteOther: "ميزان برنامج لحواسيب Windows. أرسلوا الرابط إلى حاسوبكم لتثبيته.", share: "إرسال الرابط إلى حاسوبي", shared: "تم نسخ الرابط",
    contact: "تحدثوا معنا على واتساب", contactMail: "راسلونا",
    eyebrow: "برنامج تدبير مكاتب المحاماة بالمغرب",
    h1: "مكتبكم كاملاً،|<em>على حاسوبكم.</em>",
    lede: "الموكلون والملفات، الجلسات والآجال، تعارض المصالح والوثائق، في برنامج واحد بالعربية والفرنسية. يعمل بدون إنترنت، ومعطياتكم مشفرة لا تغادر مكتبكم.",
    reassure: [["wifi", "يعمل بدون إنترنت"], ["shield", "مشفر بمعيار AES-256"], ["calendar", "التقويمان الميلادي والهجري"]],
    heroAlt: "الصفحة الرئيسية لبرنامج ميزان: جدول الجلسات والآجال، ومهام المكتب",
    logoAlt: "شعار ميزان: ميزان العدالة بالذهبي",
    proof: [["30", "يوماً للتجربة، كاملة ومجانية"], ["0", "خادم خارجي: كل شيء في مكتبكم"], ["256", "بت: مفتاح تشفير معطياتكم"], ["2", "لغتان: العربية والفرنسية"]],
    howKicker: "كيف يعمل", howTitle: "جاهز للعمل في عشر دقائق", howLede: "لا تركيب معقد، ولا خادم يحتاج إلى تقني.",
    steps: [
      ["حمّلوا وثبّتوا", "ملف تثبيت واحد لـ Windows. يعمل البرنامج مباشرة بعد التثبيت، بدون حساب ولا تسجيل."],
      ["أعدّوا مكتبكم", "اسم المكتب وكلمة المرور ومفتاح الاسترجاع، ثم مجلد النسخ الاحتياطية على قرص خارجي أو OneDrive."],
      ["أضيفوا ملفاتكم", "موكلوكم، ملفاتكم، الجلسات والآجال. ولمكتب من عدة محامين: اربطوا الحواسيب برمز واحد لكل حاسوب."],
    ],
    featuresKicker: "المزايا", featuresTitle: "كل ما يحتاجه المكتب يومياً",
    featuresLede: "صُمم ميزان لعمل المحامي بالمغرب: المحاكم، الآجال المسطرية، وموكلون تُكتب أسماؤهم بالعربية والفرنسية.",
    features: [
      { tag: "الملفات والموكلون", h: "كل ملف في صفحة واحدة", p: "معلومات الملف، الأطراف والخصوم، الجلسات، الآجال، الوثائق، المهام والوقت المصروف، وسجل كل تعديل.", li: ["بحث يتجاهل اختلاف الكتابة: أحمد وأَحمد، فاطمة وفاطمه", "رقم الملف بالمحكمة والمحكمة والمحامي المكلف", "سجل يبين من عدّل ماذا ومتى ومن أي حاسوب"], img: "matter", alt: "صفحة ملف في برنامج ميزان" },
      { tag: "الجلسات والآجال", h: "لا يفوتكم أجل", p: "تُحسب الآجال من القواعد التي يصادق عليها محامو المكتب، مع تخطي أيام السبت والأحد والعطل، وتمديد الأجل إلى أول يوم عمل.", li: ["جدول أعمال لسبعة أيام أو شهر أو ثلاثة أشهر", "الآجال الفائتة تظهر أولاً باللون الأحمر", "كل قاعدة تُسجل بسندها القانوني واسم المحامي الذي صادق عليها"], img: "calendar", alt: "جدول الجلسات والآجال في ميزان" },
      { tag: "تعارض المصالح", h: "قبل قبول أي ملف", p: `يقارن ميزان كل طرف بكل الأشخاص المسجلين: نفس رقم البطاقة، أو اسم متشابه بالعربية أو بالحروف اللاتينية. «محمد العلمي» يجد «${I}Mohamed El Alami${P}».`, li: ["تنبيه أحمر إن كان الموكل المحتمل خصماً في ملف آخر", "يُحفظ كل فحص بنتائجه وقرار المحامي ولا يمكن حذفه", "قبول ملف رغم التعارض يتطلب تعليلاً مكتوباً"], img: "conflicts", alt: "فحص تعارض المصالح في ميزان" },
      { tag: "الوثائق", h: "أحكام ومقالات ووسائل إثبات", p: `أرفقوا ملفات ${I}PDF${P} و${I}Word${P} والصور بكل ملف. تُحفظ مشفرة، وتُفتح بنقرة في برنامجها المعتاد، وكل تعديل يصبح نسخة جديدة دون فقدان القديمة.`, li: ["حتى 50 ميغابايت للملف الواحد", "النسخ السابقة متاحة دائماً", "تصل الوثيقة إلى كل حواسيب المكتب تلقائياً"], img: "documents", alt: "صفحة الوثائق في ميزان" },
    ],
    more: [
      ["نسخ احتياطية تلقائية", "نسخة مشفرة كل يوم على قرص خارجي أو مجلد OneDrive، مع استرجاع كامل على حاسوب جديد."],
      ["سجل العمليات", "كل تعديل مسجل باسم صاحبه ووقته والحاسوب، في سجل مسلسل لا يمكن تعديله."],
      ["التقويم الهجري", "التاريخ الهجري إلى جانب الميلادي في الصفحة الرئيسية."],
      ["بالعربية والفرنسية", "واجهة كاملة باللغتين، والأسماء تُكتب بأي منهما."],
      ["مفتاح استرجاع", "إن نُسيت كلمة المرور، يفتح مفتاح الاسترجاع المكتب من جديد."],
      ["تحديثات بدون فقدان", "كل نسخة جديدة تُثبَّت فوق القديمة وتحتفظ بكل المعطيات."],
    ],
    compareKicker: "لماذا ميزان", compareTitle: "مقارنة صريحة",
    compareLede: "ما تقدمه عادةً البرامج السحابية وجداول Excel والدفاتر، مقارنة بميزان.",
    compareHead: ["", "ميزان", "برامج سحابية", "Excel والدفاتر"],
    compare: [
      ["يعمل بدون إنترنت", "y", "n", "y"],
      ["المعطيات تبقى داخل المكتب", "y", "n", "y"],
      ["تشفير الملفات والوثائق", "y", "p", "n"],
      ["تعارض المصالح بالعربية والحروف اللاتينية", "y", "p", "n"],
      ["حساب الآجال مع العطل", "y", "p", "n"],
      ["عدة محامين على نفس الملفات", "y", "y", "n"],
      ["سجل يبين من عدّل ماذا", "y", "p", "n"],
    ],
    compareNote: "~ : حسب البرنامج. مقارنة عامة بين أنواع الحلول، لا تخص منتجاً بعينه.",
    officeKicker: "مكتب أو محامٍ وحده", officeTitle: "لمحامٍ وحده، أو لمكتب كامل", officeLede: "نفس البرنامج في الحالتين. يمكن البدء وحيداً ثم إضافة الزملاء لاحقاً.",
    solo: { h: "محامٍ وحده", who: "حاسوب واحد", li: ["ثبّتوا ميزان واختاروا كلمة مرور", "احفظوا مفتاح الاسترجاع في مكان آمن", "حددوا مجلد النسخ الاحتياطية، وابدؤوا العمل"] },
    firm: { h: "مكتب من عدة محامين", who: "حاسوب لكل محامٍ، وحاسوب المكتب خادماً", li: ["يصبح أحد حواسيب المكتب «خادم المكتب» بنقرة", "يُربط كل حاسوب برمز يُستعمل مرة واحدة", "يعمل كل محامٍ حتى بدون اتصال، وتتم المزامنة كل دقيقة", "إن عدّل اثنان نفس المعلومة، يختار المحامي القيمة الصحيحة، ولا يُمحى شيء"] },
    securityKicker: "الأمان", securityTitle: "السر المهني ليس خياراً", securityLede: "صُمم ميزان ليبقى ما في ملفاتكم بينكم وبين موكليكم.",
    motto: "العدل أساس الملك",
    security: [
      ["تشفير كامل", `قاعدة المعطيات مشفرة بـ ${I}SQLCipher${P} بمفتاح ${I}AES-256${P}، والوثائق مشفرة كل واحدة على حدة.`],
      ["كلمة مرور ومفتاح استرجاع", `تُحمى كلمة المرور بخوارزمية ${I}Argon2id${P}. ومفتاح الاسترجاع يُعرض مرة واحدة عند الإعداد.`],
      ["شبكة المكتب محمية", "كل رسالة بين حواسيب المكتب مشفرة وموقعة، والحاسوب الضائع يمكن إيقافه فوراً."],
      ["سجل لا يُزوَّر", "سجل العمليات مسلسل بالتشفير: أي تعديل أو حذف فيه يُكتشف."],
    ],
    faqKicker: "أسئلة", faqTitle: "أسئلة متكررة",
    faq: [
      ["هل يحتاج ميزان إلى الإنترنت؟", "لا. يعمل البرنامج كاملاً على حاسوبكم بدون اتصال. حتى مزامنة حواسيب المكتب تتم عبر الشبكة الداخلية للمكتب، لا عبر الإنترنت."],
      ["أين تُحفظ معطيات موكليّ؟", "على حاسوبكم فقط، مشفرة. لا نرسل أي معطى إلى أي خادم خارجي، ولا نستطيع نحن أنفسنا الاطلاع عليها."],
      ["ماذا يحدث بعد الثلاثين يوماً؟", "تتواصلون معنا للحصول على مفتاح اشتراك سنوي. إن لم تفعلوا، يصبح البرنامج للقراءة فقط: تبقى كل الملفات متاحة للاطلاع، ولا يُفقد أي شيء."],
      ["هل يعمل على عدة حواسيب في نفس المكتب؟", "نعم. يصبح أحد الحواسيب خادم المكتب، وتُربط به الحواسيب الأخرى برمز. يحدد الاشتراك عدد الحواسيب."],
      ["ماذا لو تعطل الحاسوب؟", "يحفظ ميزان نسخة احتياطية مشفرة كل يوم في المجلد الذي تختارونه. على حاسوب جديد، ثبّتوا ميزان واختاروا «استرجاع من نسخة احتياطية»."],
      ["لماذا يظهر تحذير من Windows عند التثبيت؟", "لأن البرنامج جديد ولم يُوقَّع رقمياً بعد. اضغطوا «مزيد من المعلومات» ثم «تشغيل على أي حال». الملف منشور مع بصمته الرقمية للتحقق منه."],
      ["هل يعمل على Mac؟", "حالياً على Windows 10 و 11 فقط."],
    ],
    finalTitle: "جربوا ميزان ثلاثين يوماً، مجاناً.",
    finalLede: "بدون بطاقة بنكية وبدون تسجيل. حمّلوا البرنامج، ثبّتوه، وأدخلوا ملفاتكم الأولى في دقائق.",
    footer: "ميزان — تدبير مكاتب المحاماة بالمغرب.", privacy: "معطياتكم لا تغادر حاسوبكم.", skip: "إلى المحتوى",
  },
  fr: {
    path: "/fr/", dir: "ltr", other: { lang: "ar", label: "العربية", path: "/" }, name: "Mizan",
    title: "Mizan — Logiciel de gestion de cabinet d'avocats au Maroc, hors ligne",
    description: "Mizan, le logiciel de gestion de cabinet d'avocats au Maroc : clients et dossiers, audiences et délais, conflits d'intérêts, documents et sauvegardes. En arabe et en français, chiffré, il fonctionne sur votre ordinateur sans Internet. Essai gratuit de 30 jours.",
    nav: [["#how", "Comment ça marche"], ["#features", "Fonctions"], ["#compare", "Pourquoi Mizan"], ["#plans", "Abonnement"], ["#security", "Sécurité"], ["#faq", "Questions"]],
    download: "Télécharger Mizan gratuitement", downloadShort: "Télécharger", note: "30 jours gratuits · sans carte bancaire · Windows 10 et 11",
    noteOther: "Mizan est un logiciel pour ordinateurs Windows. Envoyez-vous le lien pour l'installer sur votre poste.", share: "M'envoyer le lien", shared: "Lien copié",
    contact: "Parlons-en sur WhatsApp", contactMail: "Nous écrire",
    eyebrow: "Logiciel de gestion de cabinet d'avocats au Maroc",
    h1: "Tout votre cabinet,|<em>sur votre ordinateur.</em>",
    lede: "Clients et dossiers, audiences et délais, conflits d'intérêts et documents, dans un seul logiciel, en arabe et en français. Il fonctionne sans Internet et vos données, chiffrées, ne quittent jamais le cabinet.",
    reassure: [["wifi", "Fonctionne sans Internet"], ["shield", "Chiffrement AES-256"], ["calendar", "Calendriers grégorien et hégirien"]],
    heroAlt: "Accueil de Mizan : agenda des audiences et délais, tâches du cabinet",
    logoAlt: "Logo de Mizan : une balance de la justice dorée",
    proof: [["30", "jours d'essai, complets et gratuits"], ["0", "serveur externe : tout reste au cabinet"], ["256", "bits : la clé qui chiffre vos données"], ["2", "langues : arabe et français"]],
    howKicker: "Comment ça marche", howTitle: "Opérationnel en dix minutes", howLede: "Pas d'installation compliquée, pas de serveur qui demande un technicien.",
    steps: [
      ["Téléchargez et installez", "Un seul installateur Windows. Le logiciel fonctionne dès l'installation, sans compte ni inscription."],
      ["Configurez votre cabinet", "Nom du cabinet, mot de passe et clé de récupération, puis le dossier des sauvegardes sur un disque externe ou OneDrive."],
      ["Ajoutez vos dossiers", "Vos clients, vos dossiers, audiences et délais. En cabinet : reliez chaque poste par un simple code."],
    ],
    featuresKicker: "Fonctions", featuresTitle: "Tout ce dont le cabinet a besoin au quotidien",
    featuresLede: "Mizan est pensé pour l'avocat au Maroc : les juridictions, les délais de procédure, et des clients dont les noms s'écrivent en arabe comme en français.",
    features: [
      { tag: "Dossiers et clients", h: "Chaque dossier sur une seule page", p: "Informations du dossier, parties et adversaires, audiences, délais, documents, tâches, temps passé, et l'historique de chaque modification.", li: [`Recherche insensible aux variantes : ${I}أحمد${P} et ${I}أَحمد${P}, Société et SOCIETE`, "N° de dossier au tribunal, juridiction, avocat responsable", "Journal : qui a modifié quoi, quand, depuis quel ordinateur"], img: "matter", alt: "Page d'un dossier dans Mizan" },
      { tag: "Audiences et délais", h: "Aucun délai ne vous échappe", p: "Les délais sont calculés avec les règles approuvées par les avocats du cabinet, hors samedis, dimanches et jours fériés, avec prorogation au premier jour ouvrable.", li: ["Agenda sur 7 jours, un mois ou trois mois", "Les délais dépassés en tête, en rouge", "Chaque règle porte son fondement juridique et l'avocat qui l'a approuvée"], img: "calendar", alt: "Agenda des audiences et délais dans Mizan" },
      { tag: "Conflits d'intérêts", h: "Avant d'accepter un dossier", p: `Mizan compare chaque partie à toutes les personnes enregistrées : même n° de CIN, ou nom ressemblant en arabe ou en lettres latines. « Mohamed El Alami » retrouve « ${I}محمد العلمي${P} ».`, li: ["Alerte rouge si le futur client est adversaire dans un autre dossier", "Chaque vérification est conservée avec la décision de l'avocat, sans suppression possible", "Accepter malgré un conflit exige un motif écrit"], img: "conflicts", alt: "Vérification des conflits d'intérêts dans Mizan" },
      { tag: "Documents", h: "Jugements, requêtes, pièces", p: "Joignez PDF, Word et photos à chaque dossier. Ils sont conservés chiffrés, s'ouvrent d'un clic dans leur logiciel habituel, et chaque modification devient une nouvelle version sans perdre l'ancienne.", li: ["Jusqu'à 50 Mo par fichier", "Les versions précédentes restent accessibles", "Le document arrive automatiquement sur tous les postes du cabinet"], img: "documents", alt: "Documents dans Mizan" },
    ],
    more: [
      ["Sauvegardes automatiques", "Une copie chiffrée chaque jour sur un disque externe ou OneDrive, restauration complète sur un nouvel ordinateur."],
      ["Journal d'audit", "Chaque modification inscrite avec son auteur, l'heure et l'ordinateur, dans un journal chaîné infalsifiable."],
      ["Calendrier hégirien", "La date hégirienne à côté de la date grégorienne sur l'accueil."],
      ["Arabe et français", "Interface complète dans les deux langues ; les noms s'écrivent dans l'une ou l'autre."],
      ["Clé de récupération", "Mot de passe oublié ? La clé de récupération rouvre le cabinet."],
      ["Mises à jour sans perte", "Chaque nouvelle version s'installe par-dessus l'ancienne en gardant toutes les données."],
    ],
    compareKicker: "Pourquoi Mizan", compareTitle: "Une comparaison franche",
    compareLede: "Ce qu'offrent en général les logiciels en ligne, Excel et les registres papier, face à Mizan.",
    compareHead: ["", "Mizan", "Logiciels en ligne", "Excel et papier"],
    compare: [
      ["Fonctionne sans Internet", "y", "n", "y"],
      ["Les données restent au cabinet", "y", "n", "y"],
      ["Dossiers et documents chiffrés", "y", "p", "n"],
      ["Conflits d'intérêts en arabe et en lettres latines", "y", "p", "n"],
      ["Calcul des délais avec jours fériés", "y", "p", "n"],
      ["Plusieurs avocats sur les mêmes dossiers", "y", "y", "n"],
      ["Journal de qui a modifié quoi", "y", "p", "n"],
    ],
    compareNote: "~ : selon le logiciel. Comparaison générale entre types de solutions, qui ne vise aucun produit en particulier.",
    officeKicker: "Seul ou en cabinet", officeTitle: "Pour un avocat seul, ou pour tout un cabinet", officeLede: "Le même logiciel dans les deux cas. Commencez seul, ajoutez vos confrères plus tard.",
    solo: { h: "Avocat seul", who: "Un ordinateur", li: ["Installez Mizan et choisissez un mot de passe", "Gardez la clé de récupération en lieu sûr", "Choisissez le dossier des sauvegardes, et c'est parti"] },
    firm: { h: "Cabinet de plusieurs avocats", who: "Un poste par avocat, l'ordinateur du cabinet comme serveur", li: ["Un ordinateur du cabinet devient « serveur du cabinet » en un clic", "Chaque poste est relié par un code à usage unique", "Chacun travaille même hors ligne ; synchronisation toutes les minutes", "Si deux personnes modifient la même information, l'avocat choisit la bonne valeur : rien n'est écrasé"] },
    securityKicker: "Sécurité", securityTitle: "Le secret professionnel n'est pas une option", securityLede: "Mizan est conçu pour que le contenu de vos dossiers reste entre vous et vos clients.",
    motto: "العدل أساس الملك",
    security: [
      ["Chiffrement complet", "Base de données chiffrée par SQLCipher (clé AES-256), documents chiffrés un par un."],
      ["Mot de passe et clé de récupération", "Mot de passe protégé par Argon2id ; clé de récupération affichée une seule fois à l'installation."],
      ["Réseau du cabinet protégé", "Chaque message entre les postes est chiffré et signé ; un ordinateur perdu se bloque immédiatement."],
      ["Journal infalsifiable", "Le journal d'audit est chaîné cryptographiquement : toute modification ou suppression se détecte."],
    ],
    faqKicker: "Questions", faqTitle: "Questions fréquentes",
    faq: [
      ["Mizan a-t-il besoin d'Internet ?", "Non. Le logiciel fonctionne entièrement sur votre ordinateur, sans connexion. Même la synchronisation entre les postes du cabinet passe par le réseau local, pas par Internet."],
      ["Où sont conservées les données de mes clients ?", "Uniquement sur votre ordinateur, chiffrées. Aucune donnée n'est envoyée à un serveur externe ; nous-mêmes ne pouvons pas y accéder."],
      ["Que se passe-t-il après les 30 jours ?", "Contactez-nous pour une clé d'abonnement annuel. Sans clé, le logiciel passe en lecture seule : tous vos dossiers restent consultables, rien n'est perdu."],
      ["Fonctionne-t-il sur plusieurs postes du même cabinet ?", "Oui. Un ordinateur devient le serveur du cabinet et les autres s'y relient par un code. L'abonnement fixe le nombre de postes."],
      ["Et si l'ordinateur tombe en panne ?", "Mizan enregistre chaque jour une sauvegarde chiffrée dans le dossier de votre choix. Sur un nouvel ordinateur, installez Mizan et choisissez « Restaurer une sauvegarde »."],
      ["Pourquoi Windows affiche-t-il un avertissement à l'installation ?", "Parce que le logiciel est récent et pas encore signé numériquement. Cliquez sur « Informations complémentaires » puis « Exécuter quand même ». Le fichier est publié avec son empreinte pour le vérifier."],
      ["Fonctionne-t-il sur Mac ?", "Pour l'instant sous Windows 10 et 11 uniquement."],
    ],
    finalTitle: "Essayez Mizan trente jours, gratuitement.",
    finalLede: "Sans carte bancaire ni inscription. Téléchargez, installez, et saisissez vos premiers dossiers en quelques minutes.",
    footer: "Mizan — gestion de cabinet d'avocats au Maroc.", privacy: "Vos données ne quittent pas votre ordinateur.", skip: "Aller au contenu",
  },
};


// ---------------------------------------------------------------- added sections
Object.assign(t.ar, {
  demoCta: "اطلبوا عرضاً تقديمياً",
  trust: "صُمم لمكاتب المحاماة بالمغرب · بالعربية والفرنسية · بدون اشتراك سحابي",
  chips: [["calendar", "جلسة اليوم · 09:30", "المحكمة التجارية بالرباط"], ["shield", "تنبيه: تعارض مصالح محتمل", "«Mohamed El Alami» = «محمد العلمي»"], ["wifi", "تمت المزامنة", "4 حواسيب في المكتب"]],
  worksWith: "يعمل مع", compat: ["Windows 10 و 11", "Word", "PDF", "OneDrive", "Google Drive", "قرص USB", "الطابعة والماسح الضوئي"],
  dayKicker: "يوم في مكتبكم", dayTitle: "من الصباح إلى المساء، ميزان معكم", dayLede: "هكذا يبدو يوم عمل عادي مع ميزان.",
  day: [
    ["08:30", "قبل الذهاب إلى المحكمة", "تفتحون ميزان: جلسات اليوم، الآجال الفائتة في الأعلى، والمهام المستعجلة. بالتاريخين الميلادي والهجري."],
    ["11:00", "موكل جديد يتصل", "قبل قبول الملف، فحص تعارض المصالح في ثوانٍ، بالعربية والحروف اللاتينية ورقم البطاقة."],
    ["14:30", "توصلتم بتبليغ", "تختارون قاعدة الأجل وتاريخ التبليغ، فيُحسب الأجل مع تخطي العطل، ويظهر في جدول المكتب كله."],
    ["16:00", "الحكم الابتدائي", "تُرفقون نسخة PDF بالملف. تصل إلى حواسيب زملائكم تلقائياً، مشفرة."],
    ["18:30", "تغلقون الحاسوب", "يحفظ ميزان نسخة احتياطية مشفرة على OneDrive أو القرص الخارجي، بدون أي تدخل منكم."],
  ],
  tryKicker: "جربوا الآن", tryTitle: "اكتبوا اسماً، وشاهدوا تعارض المصالح",
  tryLede: "هذا مثال حي لطريقة البحث في ميزان، على ستة أشخاص من مكتب خيالي. اكتبوا الاسم بالعربية أو بالحروف اللاتينية.",
  tryLabel: "اسم الموكل المحتمل", tryPlaceholder: "مثال: Mohammed Alami", tryExamples: ["Mohammed Alami", "عبد الله الشرقاوي", "Atlas", "Fatima Bennani"],
  tryEmpty: "لا يوجد أي شخص مشابه في ملفات المكتب. يمكن قبول الملف.", tryHint: "اكتبوا حرفين على الأقل.",
  tryConflict: "تعارض: خصم في ملف مفتوح", tryClient: "موكل لدى المكتب", tryOther: "مسجل في ملف", tryMatch: "تشابه",
  tryNote: "مثال للعرض فقط. في البرنامج، يشمل البحث كل موكليكم وخصومكم وأرقام بطائقهم.",
  plansKicker: "الاشتراك", plansTitle: "اشتراك سنوي واحد، بلا مفاجآت", plansLede: "ابدؤوا بتجربة كاملة لمدة 30 يوماً. بعدها، اشتراك سنوي حسب عدد الحواسيب.",
  plans: [
    { h: "محامٍ وحده", who: "حاسوب واحد", li: ["كل المزايا بدون استثناء", "نسخ احتياطية تلقائية مشفرة", "تحديثات طيلة السنة", "مساعدة على واتساب"], cta: "trial" },
    { h: "مكتب", who: "من 2 إلى 10 حواسيب", li: ["كل مزايا المحامي وحده", "خادم المكتب على أحد حواسيبكم", "مزامنة كل دقيقة، حتى بدون إنترنت", "إيقاف حاسوب ضائع فوراً", "مساعدة في الإعداد الأول"], cta: "quote", best: "الأكثر طلباً" },
    { h: "مكتب كبير", who: "أكثر من 10 حواسيب", li: ["كل مزايا المكتب", "إعداد ونقل المعطيات معكم", "تكوين فريق المكتب", "متابعة خاصة"], cta: "quote" },
  ],
  planNote: "السعر حسب عدد الحواسيب. اطلبوا عرضاً، نجيبكم في نفس اليوم.", quote: "اطلبوا عرض سعر", startTrial: "ابدؤوا التجربة",
});
Object.assign(t.fr, {
  demoCta: "Demander une démonstration",
  trust: "Conçu pour les cabinets d'avocats au Maroc · arabe et français · sans abonnement cloud",
  chips: [["calendar", "Audience du jour · 09:30", "Tribunal de commerce de Rabat"], ["shield", "Alerte : conflit d'intérêts possible", "« Mohamed El Alami » = « محمد العلمي »"], ["wifi", "Synchronisé", "4 postes au cabinet"]],
  worksWith: "Fonctionne avec", compat: ["Windows 10 et 11", "Word", "PDF", "OneDrive", "Google Drive", "Clé USB", "Imprimante et scanner"],
  dayKicker: "Une journée au cabinet", dayTitle: "Du matin au soir, Mizan vous accompagne", dayLede: "Voici une journée ordinaire avec Mizan.",
  day: [
    ["08:30", "Avant de partir au tribunal", "Vous ouvrez Mizan : les audiences du jour, les délais dépassés en tête, les tâches urgentes. En dates grégorienne et hégirienne."],
    ["11:00", "Un nouveau client appelle", "Avant d'accepter le dossier, vérification des conflits d'intérêts en quelques secondes, en arabe, en lettres latines et par n° de CIN."],
    ["14:30", "Une notification arrive", "Vous choisissez la règle de délai et la date de notification : l'échéance est calculée hors jours fériés et apparaît dans l'agenda de tout le cabinet."],
    ["16:00", "Le jugement de première instance", "Vous joignez le PDF au dossier. Il arrive chiffré sur les postes de vos confrères, automatiquement."],
    ["18:30", "Vous éteignez l'ordinateur", "Mizan enregistre une sauvegarde chiffrée sur OneDrive ou le disque externe, sans rien vous demander."],
  ],
  tryKicker: "Essayez maintenant", tryTitle: "Tapez un nom, voyez le conflit d'intérêts",
  tryLede: "Un exemple en direct de la recherche de Mizan, sur six personnes d'un cabinet fictif. Écrivez le nom en arabe ou en lettres latines.",
  tryLabel: "Nom du futur client", tryPlaceholder: "Ex. : محمد العلمي", tryExamples: ["محمد العلمي", "Abdellah Cherkaoui", "Atlas", "Fatima Bennani"],
  tryEmpty: "Aucune personne ressemblante dans les dossiers du cabinet. Le dossier peut être accepté.", tryHint: "Tapez au moins deux lettres.",
  tryConflict: "Conflit : adversaire dans un dossier ouvert", tryClient: "Client du cabinet", tryOther: "Partie à un dossier", tryMatch: "ressemblance",
  tryNote: "Exemple de démonstration. Dans le logiciel, la recherche porte sur tous vos clients, adversaires et n° de pièces.",
  plansKicker: "Abonnement", plansTitle: "Un abonnement annuel, sans surprise", plansLede: "Commencez par un essai complet de 30 jours. Ensuite, un abonnement annuel selon le nombre de postes.",
  plans: [
    { h: "Avocat seul", who: "Un ordinateur", li: ["Toutes les fonctions, sans exception", "Sauvegardes automatiques chiffrées", "Mises à jour toute l'année", "Assistance sur WhatsApp"], cta: "trial" },
    { h: "Cabinet", who: "De 2 à 10 postes", li: ["Tout l'abonnement Avocat seul", "Serveur du cabinet sur l'un de vos ordinateurs", "Synchronisation chaque minute, même sans Internet", "Blocage immédiat d'un poste perdu", "Aide à la première installation"], cta: "quote", best: "Le plus demandé" },
    { h: "Grand cabinet", who: "Plus de 10 postes", li: ["Tout l'abonnement Cabinet", "Installation et reprise des données avec vous", "Formation de l'équipe", "Suivi dédié"], cta: "quote" },
  ],
  planNote: "Tarif selon le nombre de postes. Demandez un devis : réponse le jour même.", quote: "Demander un devis", startTrial: "Commencer l'essai",
});
t.ar.faq.splice(3, 0, ["كيف أحصل على الاشتراك؟", "تواصلوا معنا. بعد الأداء، نرسل لكم مفتاح اشتراك تلصقونه في الإعدادات، فيعمل البرنامج سنة كاملة على عدد الحواسيب المتفق عليه."]);
t.fr.faq.splice(3, 0, ["Comment obtenir l'abonnement ?", "Contactez-nous. Après paiement, nous vous envoyons une clé d'abonnement à coller dans les paramètres : le logiciel fonctionne un an sur le nombre de postes convenu."]);

// The six people of the fictitious firm used by the live conflict check.
const demoPeople = [
  { ar: "محمد العلمي", lat: "Mohamed El Alami", role: "client", matter: { ar: "العلمي ضد شركة أطلس", fr: "Alami c/ Atlas" } },
  { ar: "شركة أطلس للعقار", lat: "Atlas Immobilier SARL", role: "adverse", org: true, matter: { ar: "العلمي ضد شركة أطلس", fr: "Alami c/ Atlas" } },
  { ar: "فاطمة الزهراء بناني", lat: "Fatima Zahra Bennani", role: "client", matter: { ar: "بناني — طلاق للشقاق", fr: "Bennani — divorce" } },
  { ar: "عبد الله الشرقاوي", lat: "Abdellah Cherkaoui", role: "adverse", matter: { ar: "الناصري ضد الشرقاوي", fr: "Naciri c/ Cherkaoui" } },
  { ar: "يوسف الناصري", lat: "Youssef Naciri", role: "client", matter: { ar: "الناصري ضد الشرقاوي", fr: "Naciri c/ Cherkaoui" } },
  { ar: "خديجة التازي", lat: "Khadija Tazi", role: "other", matter: { ar: "بناني — طلاق للشقاق", fr: "Bennani — divorce" } },
];

function shot(lang, name, alt, priority = false) {
  const base = `/img/${lang}-${name}`;
  return `<img src="${base}.jpg" srcset="${base}-sm.jpg 1360w, ${base}.jpg 2720w" sizes="(max-width: 980px) 100vw, 1180px" alt="${esc(alt)}" width="2720" height="1700" ${priority ? 'fetchpriority="high"' : 'loading="lazy" decoding="async"'}>`;
}

function page(lang) {
  const L = t[lang];
  const alt = L.other;
  const dl = (cls = "btn-gold") => `<a class="btn ${cls} dl" href="${esc(cfg.download_url)}" rel="nofollow">${icon.download}${esc(L.download)}</a>`;
  const share = (cls = "btn-ghost") => `<button type="button" class="btn ${cls} share" data-share>${icon.share}<span data-share-label>${esc(L.share)}</span></button>`;
  const contact = (cls = "btn-ghost") => contactHref
    ? `<a class="btn ${cls}" href="${esc(contactHref)}"${wa ? ' target="_blank" rel="noopener"' : ""}>${wa ? icon.whatsapp : ""}${esc(wa ? L.contact : L.contactMail)}</a>` : "";
  const demo = (cls = "btn-ghost") => contactHref ? `<a class="btn ${cls}" href="${esc(contactHref)}"${wa ? ' target="_blank" rel="noopener"' : ""}>${esc(L.demoCta)}</a>` : "";
  const notes = `<span class="btn-note dl-note-win">${esc(L.note)}</span><span class="btn-note dl-note-other">${esc(L.noteOther)}</span>`;
  const ld = [
    {
      "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Mizan", alternateName: "ميزان",
      applicationCategory: "BusinessApplication", applicationSubCategory: lang === "ar" ? "برنامج تدبير مكتب المحاماة" : "Logiciel de gestion de cabinet d'avocats",
      operatingSystem: "Windows 10, Windows 11", inLanguage: ["ar", "fr"], softwareVersion: cfg.version,
      description: L.description, downloadUrl: cfg.download_url, ...(origin ? { url: abs(L.path), image: abs(`/img/${lang}-dashboard.jpg`) } : {}),
      offers: { "@type": "Offer", price: "0", priceCurrency: "MAD", description: lang === "ar" ? "تجربة مجانية لمدة 30 يوماً" : "Essai gratuit de 30 jours" },
      areaServed: { "@type": "Country", name: "Morocco" },
    },
    { "@context": "https://schema.org", "@type": "FAQPage", mainEntity: L.faq.map(([q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: a.replace(/[⁨⁩]/g, "") } })) },
    { "@context": "https://schema.org", "@type": "Organization", name: "Mizan", ...(origin ? { url: abs("/"), logo: abs("/img/emblem-512.jpg") } : {}) },
  ];
  const mark = (cls, size) => `<img class="${cls}" src="/img/emblem-512.jpg" alt="" width="${size}" height="${size}" loading="lazy" decoding="async">`;
  return `<!doctype html>
<html lang="${lang}" dir="${L.dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>${esc(L.title)}</title>
<meta name="description" content="${esc(L.description)}">
<link rel="canonical" href="${abs(L.path)}">
<link rel="alternate" hreflang="${lang}" href="${abs(L.path)}">
<link rel="alternate" hreflang="${alt.lang}" href="${abs(alt.path)}">
<link rel="alternate" hreflang="x-default" href="${abs("/")}">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Mizan">
<meta property="og:title" content="${esc(L.title)}">
<meta property="og:description" content="${esc(L.description)}">
<meta property="og:locale" content="${lang === "ar" ? "ar_MA" : "fr_MA"}">
<meta property="og:locale:alternate" content="${lang === "ar" ? "fr_MA" : "ar_MA"}">
${origin ? `<meta property="og:url" content="${abs(L.path)}">\n<meta property="og:image" content="${abs(`/img/og-${lang}.jpg`)}">` : `<meta property="og:image" content="/img/og-${lang}.jpg">`}
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#0a1424">
<link rel="icon" href="/favicon.ico" sizes="32x32">
<link rel="icon" href="/favicon-48.png" type="image/png" sizes="48x48">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
<link rel="preload" href="/fonts/amiri-${lang === "ar" ? "arabic" : "latin"}-700-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/site.css">
<script>document.documentElement.classList.add("js");if(!/Windows/i.test(navigator.userAgent)||/Windows Phone/i.test(navigator.userAgent))document.documentElement.classList.add("not-windows");</script>
<script type="application/ld+json">${JSON.stringify(ld)}</script>
</head>
<body>
<a class="skip" href="#main">${esc(L.skip)}</a>
<header class="top" id="top">
  <div class="wrap">
    <a class="brand" href="${L.path}" aria-label="${esc(L.name)}"><img src="/img/emblem-96.png" alt="" width="38" height="38"><b>${esc(L.name)}</b></a>
    <nav aria-label="${lang === "ar" ? "الأقسام" : "Sections"}">${L.nav.map(([h, l]) => `<a href="${h}">${esc(l)}</a>`).join("")}</nav>
    <a class="lang" href="${alt.path}" hreflang="${alt.lang}" lang="${alt.lang}">${alt.label}</a>
    <a class="btn btn-gold dl" href="${esc(cfg.download_url)}" rel="nofollow">${esc(L.downloadShort)}</a>
  </div>
</header>
<main id="main">
  <section class="hero">
    <div class="wrap hero-grid">
      <div>
        <p class="eyebrow">${esc(L.eyebrow)}</p>
        <h1>${L.h1.split("|").map((part) => part.replace(/^<em>(.*)<\/em>$/, (_, x) => `<em>${esc(x)}</em>`).replace(/^(?!<em>)(.*)$/, (_, x) => esc(x))).join("<br>")}</h1>
        <p class="lede">${esc(L.lede)}</p>
        <div class="cta">${dl()}${share()}${demo()}</div>
        ${notes}
        <ul class="reassure">${L.reassure.map(([i, s]) => `<li>${icon[i]}${esc(s)}</li>`).join("")}</ul>
      </div>
      <figure class="mark"><img src="/img/logo-lockup.webp" alt="${esc(L.logoAlt)}" width="580" height="682" fetchpriority="high"></figure>
    </div>
  </section>
  <div class="wrap stage">
    <figure class="window">${shot(lang, "dashboard", L.heroAlt, true)}</figure>
    ${L.chips.map(([i, a, b], n) => `<div class="chip chip-${n + 1}" aria-hidden="true"><span class="chip-icon">${icon[i]}</span><span><b>${esc(a)}</b><small>${esc(b)}</small></span></div>`).join("")}
  </div>
  <div class="wrap compat"><span>${esc(L.worksWith)}</span><ul>${L.compat.map((c) => `<li>${esc(c)}</li>`).join("")}</ul></div>

  <section class="proof" aria-label="${lang === "ar" ? "ميزان بالأرقام" : "Mizan en chiffres"}">
    <div class="wrap"><ul>${L.proof.map(([n, s]) => `<li class="reveal"><b>${n}</b><span>${esc(s)}</span></li>`).join("")}</ul></div>
  </section>

  <section id="day">
    <div class="wrap">
      <header class="section-head reveal"><p class="kicker">${esc(L.dayKicker)}</p><h2>${esc(L.dayTitle)}</h2><p>${esc(L.dayLede)}</p></header>
      <ol class="day">${L.day.map(([time, h, p]) => `<li class="reveal"><time>${time}</time><div><h3>${esc(h)}</h3><p>${esc(p)}</p></div></li>`).join("")}</ol>
    </div>
  </section>

  <section id="how">
    <div class="wrap">
      <header class="section-head reveal"><p class="kicker">${esc(L.howKicker)}</p><h2>${esc(L.howTitle)}</h2><p>${esc(L.howLede)}</p></header>
      <ol class="steps">${L.steps.map(([h, p]) => `<li class="reveal"><h3>${esc(h)}</h3><p>${esc(p)}</p></li>`).join("")}</ol>
    </div>
  </section>

  <section id="features">
    <div class="wrap">
      <header class="section-head reveal"><p class="kicker">${esc(L.featuresKicker)}</p><h2>${esc(L.featuresTitle)}</h2><p>${esc(L.featuresLede)}</p></header>
      ${L.features.map((f) => `
      <article class="feature">
        <div class="feature-text reveal">
          <span class="tag">${esc(f.tag)}</span>
          <h3>${esc(f.h)}</h3>
          <p>${esc(f.p)}</p>
          <ul>${f.li.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>
        </div>
        <figure class="shot reveal">${shot(lang, f.img, f.alt)}</figure>
      </article>`).join("")}
      <ul class="more">${L.more.map(([b, s]) => `<li class="reveal"><b>${esc(b)}</b><span>${esc(s)}</span></li>`).join("")}</ul>
    </div>
  </section>

  <section id="try">
    <div class="wrap">
      <div class="try reveal">
        <div class="try-text">
          <p class="kicker">${esc(L.tryKicker)}</p>
          <h2>${esc(L.tryTitle)}</h2>
          <p>${esc(L.tryLede)}</p>
          <p class="try-note">${esc(L.tryNote)}</p>
        </div>
        <div class="try-box">
          <label for="try-name">${esc(L.tryLabel)}</label>
          <input id="try-name" type="search" autocomplete="off" spellcheck="false" placeholder="${esc(L.tryPlaceholder)}">
          <div class="try-examples">${L.tryExamples.map((x) => `<button type="button" data-try="${esc(x)}">${esc(x)}</button>`).join("")}</div>
          <ul class="try-results" id="try-results" aria-live="polite"></ul>
        </div>
      </div>
    </div>
  </section>

  <section id="compare">
    <div class="wrap">
      <header class="section-head reveal"><p class="kicker">${esc(L.compareKicker)}</p><h2>${esc(L.compareTitle)}</h2><p>${esc(L.compareLede)}</p></header>
      <div class="table-scroll reveal">
        <table class="compare">
          <thead><tr>${L.compareHead.map((h, i) => `<th scope="col"${i === 1 ? ' class="us"' : ""}>${esc(h)}</th>`).join("")}</tr></thead>
          <tbody>${L.compare.map(([row, ...cells]) => `<tr><th scope="row">${esc(row)}</th>${cells.map((c, i) => `<td${i === 0 ? ' class="us"' : ""}><span class="${c}" aria-label="${c === "y" ? (lang === "ar" ? "نعم" : "oui") : c === "n" ? (lang === "ar" ? "لا" : "non") : (lang === "ar" ? "حسب البرنامج" : "selon le logiciel")}"></span></td>`).join("")}</tr>`).join("")}</tbody>
        </table>
      </div>
      <p class="compare-note">${esc(L.compareNote)}</p>
    </div>
  </section>

  <section id="plans">
    <div class="wrap">
      <header class="section-head reveal"><p class="kicker">${esc(L.plansKicker)}</p><h2>${esc(L.plansTitle)}</h2><p>${esc(L.plansLede)}</p></header>
      <div class="plans">
        ${L.plans.map((pl) => `<article class="plan reveal${pl.best ? " best" : ""}">${pl.best ? `<span class="badge">${esc(pl.best)}</span>` : ""}<h3>${esc(pl.h)}</h3><p class="who">${esc(pl.who)}</p><ul>${pl.li.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>${pl.cta === "trial" || !contactHref ? `<a class="btn ${pl.best ? "btn-gold" : "btn-ink"}" href="${esc(cfg.download_url)}" rel="nofollow">${esc(L.startTrial)}</a>` : `<a class="btn ${pl.best ? "btn-gold" : "btn-ink"}" href="${esc(contactHref)}"${wa ? ' target="_blank" rel="noopener"' : ""}>${esc(L.quote)}</a>`}</article>`).join("")}
      </div>
      <p class="compare-note">${esc(L.planNote)}</p>
    </div>
  </section>

  <section id="security" class="vault">
    <div class="wrap grid">
      <div class="reveal">
        <p class="kicker">${esc(L.securityKicker)}</p>
        <h2>${esc(L.securityTitle)}</h2>
        <p>${esc(L.securityLede)}</p>
        <p class="motto" lang="ar" dir="rtl">${esc(L.motto)}</p>
        ${mark("seal", 120)}
      </div>
      <dl class="reveal">${L.security.map(([dt, dd]) => `<dt>${esc(dt)}</dt><dd>${esc(dd)}</dd>`).join("")}</dl>
    </div>
  </section>

  <section id="faq">
    <div class="wrap faq">
      <header class="section-head reveal"><p class="kicker">${esc(L.faqKicker)}</p><h2>${esc(L.faqTitle)}</h2></header>
      ${L.faq.map(([q, a]) => `<details><summary>${esc(q)}</summary><p>${esc(a)}</p></details>`).join("")}
    </div>
  </section>

  <section class="final">
    <div class="wrap reveal">
      ${mark("", 96)}
      <h2>${esc(L.finalTitle)}</h2>
      <p>${esc(L.finalLede)}</p>
      <div class="cta">${dl()}${share()}${contact()}</div>
      ${notes}
    </div>
  </section>
</main>
<footer>
  <div class="wrap">
    <a class="brand" href="${L.path}"><img src="/img/emblem-96.png" alt="" width="30" height="30"><b>${esc(L.name)}</b></a>
    <span>${esc(L.footer)} ${esc(L.privacy)}</span>
    <nav><a href="${alt.path}" hreflang="${alt.lang}" lang="${alt.lang}">${alt.label}</a>${cfg.email ? `<a href="mailto:${esc(cfg.email)}">${esc(cfg.email)}</a>` : ""}</nav>
  </div>
</footer>
<script src="/site.js" defer></script>
<script type="application/json" id="i18n">${JSON.stringify({ shared: L.shared, title: L.title, url: cfg.download_url, lang, people: demoPeople, w: { empty: L.tryEmpty, hint: L.tryHint, conflict: L.tryConflict, client: L.tryClient, other: L.tryOther, match: L.tryMatch } })}</script>
</body>
</html>
`;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, "fr"), { recursive: true });
cpSync(join(here, "src"), out, { recursive: true });
writeFileSync(join(out, "index.html"), page("ar"));
writeFileSync(join(out, "fr", "index.html"), page("fr"));
writeFileSync(join(out, "404.html"), page("ar").replace("<title>", '<meta name="robots" content="noindex">\n<title>'));
writeFileSync(join(out, "robots.txt"), `User-agent: *\nAllow: /\n${origin ? `Sitemap: ${abs("/sitemap.xml")}\n` : ""}`);
const today = new Date().toISOString().slice(0, 10);
writeFileSync(join(out, "sitemap.xml"), `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${["ar", "fr"].map((l) => `  <url><loc>${abs(t[l].path)}</loc><lastmod>${today}</lastmod>
    <xhtml:link rel="alternate" hreflang="ar" href="${abs("/")}"/>
    <xhtml:link rel="alternate" hreflang="fr" href="${abs("/fr/")}"/>
    <xhtml:link rel="alternate" hreflang="x-default" href="${abs("/")}"/>
  </url>`).join("\n")}
</urlset>
`);
// The inline script only sets two classes before first paint (no flash of the wrong
// download note); its hash is allowed by the content security policy below.
const inline = 'document.documentElement.classList.add("js");if(!/Windows/i.test(navigator.userAgent)||/Windows Phone/i.test(navigator.userAgent))document.documentElement.classList.add("not-windows");';
const { createHash } = await import("node:crypto");
const hash = createHash("sha256").update(inline).digest("base64");
writeFileSync(join(out, "_headers"), `/fonts/*\n  Cache-Control: public, max-age=31536000, immutable\n/img/*\n  Cache-Control: public, max-age=604800\n/*\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: strict-origin-when-cross-origin\n  Permissions-Policy: camera=(), microphone=(), geolocation=()\n  Content-Security-Policy: default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self' 'sha256-${hash}'; font-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'self'\n`);
console.log("Built dist/ (ar, fr).");
