// Builds the Mizan website into dist/: one page per language (Arabic at /, French at
// /fr/), with search-engine tags, structured data, sitemap and robots. No dependencies:
// `node build.mjs`. Settings (domain, download link, contact) in site.config.json.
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

const t = {
  ar: {
    path: "/", dir: "rtl", other: { lang: "fr", label: "Français", path: "/fr/" },
    title: "ميزان — برنامج تدبير مكتب المحاماة بالمغرب، يعمل بدون إنترنت",
    description: "ميزان برنامج لتدبير مكاتب المحاماة بالمغرب: الموكلون والملفات، الجلسات والآجال، تعارض المصالح، الوثائق والنسخ الاحتياطية. بالعربية والفرنسية، مشفر، ويعمل على حاسوبكم بدون إنترنت. جربوه 30 يوماً مجاناً.",
    nav: [["#features", "المزايا"], ["#office", "مكتب أو محامٍ وحده"], ["#security", "الأمان"], ["#faq", "أسئلة"]],
    download: "تحميل ميزان", downloadNote: "Windows · تجربة 30 يوماً", contact: "طلب عرض سعر",
    eyebrow: "برنامج تدبير مكاتب المحاماة بالمغرب",
    h1: "مكتبكم كاملاً،|على حاسوبكم.",
    lede: "الموكلون والملفات، الجلسات والآجال، تعارض المصالح والوثائق، في برنامج واحد بالعربية والفرنسية. يعمل بدون إنترنت، ومعطياتكم مشفرة لا تغادر مكتبكم.",
    facts: ["Windows 10 و 11", "بالعربية والفرنسية", "بدون إنترنت", "بدون اشتراك سحابي"],
    heroAlt: "الصفحة الرئيسية لبرنامج ميزان: جدول الجلسات والآجال، ومهام المكتب",
    heroCaption: "الصفحة الرئيسية: التاريخ الميلادي والهجري، الجلسات والآجال القادمة، والآجال الفائتة في الأعلى.",
    principles: [
      ["١", "بدون إنترنت", "يعمل البرنامج على حاسوبكم. لا ينقطع العمل إن انقطع الاتصال، ولا تنتظرون أي موقع."],
      ["٢", "مشفر من الأساس", "قاعدة المعطيات والوثائق مشفرة على القرص. لا تُفتح إلا بكلمة مروركم."],
      ["٣", "لكم وحدكم", "لا سحابة ولا خادم خارجي. ملفات موكليكم تبقى في مكتبكم، كما يفرض السر المهني."],
    ],
    featuresTitle: "كل ما يحتاجه المكتب يومياً",
    featuresLede: "صُمم ميزان لعمل المحامي بالمغرب: المحاكم، الأجال المسطرية، وموكلون تُكتب أسماؤهم بالعربية والفرنسية.",
    features: [
      { tag: "الملفات والموكلون", h: "كل ملف في صفحة واحدة", p: "معلومات الملف، الأطراف والخصوم، الجلسات، الآجال، الوثائق، المهام والوقت المصروف، وسجل كل تعديل.", li: ["بحث يتجاهل اختلاف الكتابة: أحمد وأَحمد، فاطمة وفاطمه", "رقم الملف بالمحكمة والمحكمة والمحامي المكلف", "سجل يبين من عدّل ماذا ومتى ومن أي حاسوب"], img: "matter", alt: "صفحة ملف في برنامج ميزان" },
      { tag: "الجلسات والآجال", h: "لا يفوتكم أجل", p: "تُحسب الآجال من القواعد التي يصادق عليها محامو المكتب، مع تخطي أيام السبت والأحد والعطل، وتمديد الأجل إلى أول يوم عمل.", li: ["جدول أعمال لسبعة أيام أو شهر أو ثلاثة أشهر", "الآجال الفائتة تظهر أولاً باللون الأحمر", "كل قاعدة تُسجل بسندها القانوني واسم المحامي الذي صادق عليها"], img: "calendar", alt: "جدول الجلسات والآجال في ميزان" },
      { tag: "تعارض المصالح", h: "قبل قبول أي ملف", p: "يقارن ميزان كل طرف بكل الأشخاص المسجلين: نفس رقم البطاقة، أو اسم متشابه بالعربية أو بالحروف اللاتينية. «محمد العلمي» يجد «\u2068Mohamed El Alami\u2069».", li: ["تنبيه أحمر إن كان الموكل المحتمل خصماً في ملف آخر", "يُحفظ كل فحص بنتائجه وقرار المحامي ولا يمكن حذفه", "قبول ملف رغم التعارض يتطلب تعليلاً مكتوباً"], img: "conflicts", alt: "فحص تعارض المصالح في ميزان" },
      { tag: "الوثائق", h: "أحكام ومقالات ووسائل إثبات", p: "أرفقوا ملفات \u2068PDF\u2069 و\u2068Word\u2069 والصور بكل ملف. تُحفظ مشفرة، وتُفتح بنقرة في برنامجها المعتاد، وكل تعديل يصبح نسخة جديدة دون فقدان القديمة.", li: ["حتى 50 ميغابايت للملف الواحد", "النسخ السابقة متاحة دائماً", "تصل الوثيقة إلى كل حواسيب المكتب تلقائياً"], img: "documents", alt: "صفحة الوثائق في ميزان" },
    ],
    more: [
      ["نسخ احتياطية تلقائية", "نسخة مشفرة كل يوم على قرص خارجي أو مجلد OneDrive، مع استرجاع كامل على حاسوب جديد."],
      ["سجل العمليات", "كل تعديل مسجل باسم صاحبه ووقته والحاسوب، في سجل مسلسل لا يمكن تعديله."],
      ["التقويم الهجري", "التاريخ الهجري إلى جانب الميلادي في الصفحة الرئيسية."],
      ["بالعربية والفرنسية", "واجهة كاملة باللغتين، والأسماء تُكتب بأي منهما."],
      ["مفتاح استرجاع", "إن نُسيت كلمة المرور، يفتح مفتاح الاسترجاع المكتب من جديد."],
      ["تحديثات بدون فقدان", "كل نسخة جديدة تُثبَّت فوق القديمة وتحتفظ بكل المعطيات."],
    ],
    officeTitle: "لمحامٍ وحده، أو لمكتب كامل",
    officeLede: "نفس البرنامج في الحالتين. يمكن البدء وحيداً ثم إضافة الزملاء لاحقاً.",
    solo: { h: "محامٍ وحده", who: "حاسوب واحد", li: ["ثبّتوا ميزان واختاروا كلمة مرور", "احفظوا مفتاح الاسترجاع في مكان آمن", "حددوا مجلد النسخ الاحتياطية، وابدؤوا العمل"] },
    firm: { h: "مكتب من عدة محامين", who: "حاسوب لكل محامٍ، وحاسوب المكتب خادماً", li: ["يصبح أحد حواسيب المكتب «خادم المكتب» بنقرة", "يُربط كل حاسوب برمز يُستعمل مرة واحدة", "يعمل كل محامٍ حتى بدون اتصال، وتتم المزامنة كل دقيقة", "إن عدّل اثنان نفس المعلومة، يختار المحامي القيمة الصحيحة، ولا يُمحى شيء"] },
    securityTitle: "السر المهني ليس خياراً",
    securityLede: "صُمم ميزان ليبقى ما في ملفاتكم بينكم وبين موكليكم.",
    motto: "العدل أساس الملك",
    security: [
      ["تشفير كامل", "قاعدة المعطيات مشفرة بـ SQLCipher بمفتاح AES-256، والوثائق مشفرة كل واحدة على حدة."],
      ["كلمة مرور ومفتاح استرجاع", "تُحمى كلمة المرور بخوارزمية Argon2id. ومفتاح الاسترجاع يُعرض مرة واحدة عند الإعداد."],
      ["شبكة المكتب محمية", "كل رسالة بين حواسيب المكتب مشفرة وموقعة، والحاسوب الضائع يمكن إيقافه فوراً."],
      ["سجل لا يُزوَّر", "سجل العمليات مسلسل بالتشفير: أي تعديل أو حذف فيه يُكتشف."],
    ],
    faqTitle: "أسئلة متكررة",
    faq: [
      ["هل يحتاج ميزان إلى الإنترنت؟", "لا. يعمل البرنامج كاملاً على حاسوبكم بدون اتصال. الإنترنت غير ضروري حتى لمزامنة حواسيب المكتب، التي تتم عبر الشبكة الداخلية للمكتب."],
      ["أين تُحفظ معطيات موكليّ؟", "على حاسوبكم فقط، مشفرة. لا نرسل أي معطى إلى أي خادم خارجي، ولا نستطيع نحن أنفسنا الاطلاع عليها."],
      ["ماذا يحدث بعد الثلاثين يوماً؟", "تتواصلون معنا للحصول على مفتاح اشتراك سنوي. إن لم تفعلوا، يصبح البرنامج للقراءة فقط: تبقى كل الملفات متاحة للاطلاع، ولا يُفقد أي شيء."],
      ["هل يعمل على عدة حواسيب في نفس المكتب؟", "نعم. يصبح أحد الحواسيب خادم المكتب، وتُربط به الحواسيب الأخرى برمز. يحدد الاشتراك عدد الحواسيب."],
      ["ماذا لو تعطل الحاسوب؟", "يحفظ ميزان نسخة احتياطية مشفرة كل يوم في المجلد الذي تختارونه. على حاسوب جديد، ثبّتوا ميزان واختاروا «استرجاع من نسخة احتياطية»."],
      ["هل يعمل على Mac؟", "حالياً على Windows 10 و 11 فقط."],
    ],
    finalTitle: "جربوا ميزان ثلاثين يوماً، مجاناً.",
    finalLede: "بدون بطاقة بنكية وبدون تسجيل. حمّلوا البرنامج، ثبّتوه، وأدخلوا ملفاتكم الأولى في دقائق.",
    footer: "ميزان — تدبير مكاتب المحاماة.",
    privacy: "معطياتكم لا تغادر حاسوبكم.",
  },
  fr: {
    path: "/fr/", dir: "ltr", other: { lang: "ar", label: "العربية", path: "/" },
    title: "Mizan — Logiciel de gestion de cabinet d'avocats au Maroc, hors ligne",
    description: "Mizan, le logiciel de gestion de cabinet d'avocats au Maroc : clients et dossiers, audiences et délais, conflits d'intérêts, documents et sauvegardes. En arabe et en français, chiffré, il fonctionne sur votre ordinateur sans Internet. Essai gratuit de 30 jours.",
    nav: [["#features", "Fonctions"], ["#office", "Seul ou en cabinet"], ["#security", "Sécurité"], ["#faq", "Questions"]],
    download: "Télécharger Mizan", downloadNote: "Windows · essai 30 jours", contact: "Demander un devis",
    eyebrow: "Logiciel de gestion de cabinet d'avocats au Maroc",
    h1: "Tout votre cabinet,|sur votre ordinateur.",
    lede: "Clients et dossiers, audiences et délais, conflits d'intérêts et documents, dans un seul logiciel, en arabe et en français. Il fonctionne sans Internet et vos données, chiffrées, ne quittent jamais le cabinet.",
    facts: ["Windows 10 et 11", "Arabe et français", "Sans Internet", "Sans abonnement cloud"],
    heroAlt: "Accueil de Mizan : agenda des audiences et délais, tâches du cabinet",
    heroCaption: "L'accueil : date grégorienne et hégirienne, audiences et délais à venir, délais dépassés en tête.",
    principles: [
      ["1", "Sans Internet", "Le logiciel tourne sur votre ordinateur. Une coupure de connexion n'arrête pas le travail, aucun site à attendre."],
      ["2", "Chiffré d'origine", "La base de données et les documents sont chiffrés sur le disque. Seul votre mot de passe les ouvre."],
      ["3", "À vous seuls", "Ni cloud, ni serveur externe. Les dossiers de vos clients restent au cabinet, comme l'exige le secret professionnel."],
    ],
    featuresTitle: "Tout ce dont le cabinet a besoin au quotidien",
    featuresLede: "Mizan est pensé pour l'avocat au Maroc : les juridictions, les délais de procédure, et des clients dont les noms s'écrivent en arabe comme en français.",
    features: [
      { tag: "Dossiers et clients", h: "Chaque dossier sur une seule page", p: "Informations du dossier, parties et adversaires, audiences, délais, documents, tâches, temps passé, et l'historique de chaque modification.", li: ["Recherche insensible aux variantes : \u2068أحمد\u2069 et \u2068أَحمد\u2069, Société et SOCIETE", "N° de dossier au tribunal, juridiction, avocat responsable", "Journal : qui a modifié quoi, quand, depuis quel ordinateur"], img: "matter", alt: "Page d'un dossier dans Mizan" },
      { tag: "Audiences et délais", h: "Aucun délai ne vous échappe", p: "Les délais sont calculés avec les règles approuvées par les avocats du cabinet, hors samedis, dimanches et jours fériés, avec prorogation au premier jour ouvrable.", li: ["Agenda sur 7 jours, un mois ou trois mois", "Les délais dépassés en tête, en rouge", "Chaque règle porte son fondement juridique et l'avocat qui l'a approuvée"], img: "calendar", alt: "Agenda des audiences et délais dans Mizan" },
      { tag: "Conflits d'intérêts", h: "Avant d'accepter un dossier", p: "Mizan compare chaque partie à toutes les personnes enregistrées : même n° de CIN, ou nom ressemblant en arabe ou en lettres latines. « Mohamed El Alami » retrouve « \u2068محمد العلمي\u2069 ».", li: ["Alerte rouge si le futur client est adversaire dans un autre dossier", "Chaque vérification est conservée avec la décision de l'avocat, sans suppression possible", "Accepter malgré un conflit exige un motif écrit"], img: "conflicts", alt: "Vérification des conflits d'intérêts dans Mizan" },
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
    officeTitle: "Pour un avocat seul, ou pour tout un cabinet",
    officeLede: "Le même logiciel dans les deux cas. Commencez seul, ajoutez vos confrères plus tard.",
    solo: { h: "Avocat seul", who: "Un ordinateur", li: ["Installez Mizan et choisissez un mot de passe", "Gardez la clé de récupération en lieu sûr", "Choisissez le dossier des sauvegardes, et c'est parti"] },
    firm: { h: "Cabinet de plusieurs avocats", who: "Un poste par avocat, l'ordinateur du cabinet comme serveur", li: ["Un ordinateur du cabinet devient « serveur du cabinet » en un clic", "Chaque poste est relié par un code à usage unique", "Chacun travaille même hors ligne ; synchronisation toutes les minutes", "Si deux personnes modifient la même information, l'avocat choisit la bonne valeur : rien n'est écrasé"] },
    securityTitle: "Le secret professionnel n'est pas une option",
    securityLede: "Mizan est conçu pour que le contenu de vos dossiers reste entre vous et vos clients.",
    motto: "العدل أساس الملك",
    security: [
      ["Chiffrement complet", "Base de données chiffrée par SQLCipher (clé AES-256), documents chiffrés un par un."],
      ["Mot de passe et clé de récupération", "Mot de passe protégé par Argon2id ; clé de récupération affichée une seule fois à l'installation."],
      ["Réseau du cabinet protégé", "Chaque message entre les postes est chiffré et signé ; un ordinateur perdu se bloque immédiatement."],
      ["Journal infalsifiable", "Le journal d'audit est chaîné cryptographiquement : toute modification ou suppression se détecte."],
    ],
    faqTitle: "Questions fréquentes",
    faq: [
      ["Mizan a-t-il besoin d'Internet ?", "Non. Le logiciel fonctionne entièrement sur votre ordinateur, sans connexion. Même la synchronisation entre les postes du cabinet passe par le réseau local, pas par Internet."],
      ["Où sont conservées les données de mes clients ?", "Uniquement sur votre ordinateur, chiffrées. Aucune donnée n'est envoyée à un serveur externe ; nous-mêmes ne pouvons pas y accéder."],
      ["Que se passe-t-il après les 30 jours ?", "Contactez-nous pour une clé d'abonnement annuel. Sans clé, le logiciel passe en lecture seule : tous vos dossiers restent consultables, rien n'est perdu."],
      ["Fonctionne-t-il sur plusieurs postes du même cabinet ?", "Oui. Un ordinateur devient le serveur du cabinet et les autres s'y relient par un code. L'abonnement fixe le nombre de postes."],
      ["Et si l'ordinateur tombe en panne ?", "Mizan enregistre chaque jour une sauvegarde chiffrée dans le dossier de votre choix. Sur un nouvel ordinateur, installez Mizan et choisissez « Restaurer une sauvegarde »."],
      ["Fonctionne-t-il sur Mac ?", "Pour l'instant sous Windows 10 et 11 uniquement."],
    ],
    finalTitle: "Essayez Mizan trente jours, gratuitement.",
    finalLede: "Sans carte bancaire ni inscription. Téléchargez, installez, et saisissez vos premiers dossiers en quelques minutes.",
    footer: "Mizan — gestion de cabinet d'avocats.",
    privacy: "Vos données ne quittent pas votre ordinateur.",
  },
};

function page(lang) {
  const L = t[lang];
  const img = (name) => `/img/${lang}-${name}.jpg`;
  const download = `<a class="btn btn-ink" href="${esc(cfg.download_url)}" rel="nofollow">${esc(L.download)} <small>${esc(L.downloadNote)}</small></a>`;
  const contact = contactHref ? `<a class="btn btn-line" href="${esc(contactHref)}"${wa ? ' target="_blank" rel="noopener"' : ""}>${esc(L.contact)}</a>` : "";
  const features = L.features.map((f) => `
      <article class="feature">
        <div class="feature-text">
          <span class="tag">${esc(f.tag)}</span>
          <h3>${esc(f.h)}</h3>
          <p>${esc(f.p)}</p>
          <ul>${f.li.map((x) => `<li>${esc(x)}</li>`).join("")}</ul>
        </div>
        <figure class="shot"><img src="${img(f.img)}" alt="${esc(f.alt)}" width="2720" height="1700" loading="lazy" decoding="async"></figure>
      </article>`).join("");
  const ld = [
    {
      "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Mizan", alternateName: "ميزان",
      applicationCategory: "BusinessApplication", applicationSubCategory: lang === "ar" ? "برنامج تدبير مكتب المحاماة" : "Logiciel de gestion de cabinet d'avocats",
      operatingSystem: "Windows 10, Windows 11", inLanguage: ["ar", "fr"], softwareVersion: cfg.version,
      description: L.description, downloadUrl: cfg.download_url, ...(origin ? { url: abs(L.path), image: abs(`/img/${lang}-dashboard.jpg`) } : {}),
      offers: { "@type": "Offer", price: "0", priceCurrency: "MAD", description: lang === "ar" ? "تجربة مجانية لمدة 30 يوماً" : "Essai gratuit de 30 jours" },
      areaServed: { "@type": "Country", name: "Morocco" },
    },
    { "@context": "https://schema.org", "@type": "FAQPage", mainEntity: L.faq.map(([q, a]) => ({ "@type": "Question", name: q, acceptedAnswer: { "@type": "Answer", text: a } })) },
  ];
  const alt = L.other;
  return `<!doctype html>
<html lang="${lang}" dir="${L.dir}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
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
${origin ? `<meta property="og:url" content="${abs(L.path)}">\n<meta property="og:image" content="${abs(`/img/og-${lang}.jpg`)}">` : `<meta property="og:image" content="/img/og-${lang}.jpg">`}
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="theme-color" content="#111a24">
<link rel="icon" href="/mizan-mark.svg" type="image/svg+xml">
<link rel="preload" href="/fonts/amiri-${lang === "ar" ? "arabic" : "latin"}-700-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/site.css">
<script type="application/ld+json">${JSON.stringify(ld)}</script>
</head>
<body>
<a class="skip" href="#main">${lang === "ar" ? "إلى المحتوى" : "Aller au contenu"}</a>
<header class="top" id="top">
  <div class="wrap">
    <a class="brand" href="${L.path}" aria-label="Mizan"><img src="/mizan-mark.svg" alt="" width="34" height="34"><b>${lang === "ar" ? "ميزان" : "Mizan"}</b></a>
    <nav aria-label="${lang === "ar" ? "الأقسام" : "Sections"}">${L.nav.map(([h, l]) => `<a href="${h}">${esc(l)}</a>`).join("")}</nav>
    <a class="lang" href="${alt.path}" hreflang="${alt.lang}" lang="${alt.lang}">${alt.label}</a>
    <a class="btn btn-ink" href="${esc(cfg.download_url)}" rel="nofollow">${esc(L.download)}</a>
  </div>
</header>
<main id="main">
  <section class="hero">
    <div class="wrap">
      <p class="eyebrow">${esc(L.eyebrow)}</p>
      <h1>${L.h1.split("|").map(esc).join("<br>")}</h1>
      <p class="lede">${esc(L.lede)}</p>
      <div class="cta">${download}${contact}</div>
      <ul class="facts">${L.facts.map((f) => `<li>${esc(f)}</li>`).join("")}</ul>
      <figure class="window">
        <img src="${img("dashboard")}" alt="${esc(L.heroAlt)}" width="2720" height="1700" fetchpriority="high">
        <figcaption>${esc(L.heroCaption)}</figcaption>
      </figure>
      <div class="principles">${L.principles.map(([n, h, p]) => `<div><span class="n">${n}</span><h3>${esc(h)}</h3><p>${esc(p)}</p></div>`).join("")}</div>
    </div>
  </section>

  <section id="features">
    <div class="wrap">
      <header class="section-head"><h2>${esc(L.featuresTitle)}</h2><p>${esc(L.featuresLede)}</p></header>
      ${features}
      <ul class="more">${L.more.map(([b, s]) => `<li><b>${esc(b)}</b><span>${esc(s)}</span></li>`).join("")}</ul>
    </div>
  </section>

  <section id="office">
    <div class="wrap">
      <header class="section-head"><h2>${esc(L.officeTitle)}</h2><p>${esc(L.officeLede)}</p></header>
      <div class="editions">
        ${[L.solo, L.firm].map((e) => `<article><h3>${esc(e.h)}</h3><p class="who">${esc(e.who)}</p><ol>${e.li.map((x) => `<li>${esc(x)}</li>`).join("")}</ol></article>`).join("")}
      </div>
    </div>
  </section>

  <section id="security" class="vault">
    <div class="wrap grid">
      <div>
        <h2>${esc(L.securityTitle)}</h2>
        <p>${esc(L.securityLede)}</p>
        <p class="motto" lang="ar" dir="rtl">${esc(L.motto)}</p>
      </div>
      <dl>${L.security.map(([dt, dd]) => `<dt>${esc(dt)}</dt><dd>${esc(dd)}</dd>`).join("")}</dl>
    </div>
  </section>

  <section id="faq">
    <div class="wrap faq">
      <header class="section-head"><h2>${esc(L.faqTitle)}</h2></header>
      ${L.faq.map(([q, a]) => `<details><summary>${esc(q)}</summary><p>${esc(a)}</p></details>`).join("")}
    </div>
  </section>

  <section class="final">
    <div class="wrap">
      <h2>${esc(L.finalTitle)}</h2>
      <p>${esc(L.finalLede)}</p>
      <div class="cta">${download}${contact}</div>
    </div>
  </section>
</main>
<footer>
  <div class="wrap">
    <a class="brand" href="${L.path}"><img src="/mizan-mark.svg" alt="" width="26" height="26"><b>${lang === "ar" ? "ميزان" : "Mizan"}</b></a>
    <span>${esc(L.footer)} ${esc(L.privacy)}</span>
    <nav><a href="${alt.path}" hreflang="${alt.lang}" lang="${alt.lang}">${alt.label}</a>${cfg.email ? `<a href="mailto:${esc(cfg.email)}">${esc(cfg.email)}</a>` : ""}</nav>
  </div>
</footer>
<script>
  // A hairline under the header once the page scrolls.
  const top = document.getElementById("top");
  addEventListener("scroll", () => top.classList.toggle("scrolled", scrollY > 8), { passive: true });
</script>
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
writeFileSync(join(out, "_headers"), `/fonts/*\n  Cache-Control: public, max-age=31536000, immutable\n/img/*\n  Cache-Control: public, max-age=604800\n/*\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: strict-origin-when-cross-origin\n  Content-Security-Policy: default-src 'self'; img-src 'self' data:; style-src 'self'; script-src 'self' 'unsafe-inline'; font-src 'self'; frame-ancestors 'none'\n`);
console.log("Built dist/ (ar, fr).");
