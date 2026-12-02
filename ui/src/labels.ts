// Labels for record fields and choices, in Arabic and French. Field keys match the
// entity definitions in crates/cabinet-core/src/entities.rs.
import type { Lang } from "./i18n";

type Dict = Record<string, string>;

const fields: Record<Lang, Dict> = {
  ar: {
    kind: "النوع", name_ar: "الاسم بالعربية", name_latin: "الاسم بالحروف اللاتينية", id_type: "نوع الوثيقة",
    id_number: "رقم الوثيقة", phone: "الهاتف", email: "البريد الإلكتروني", address: "العنوان", city: "المدينة",
    notes: "ملاحظات", is_client: "موكل", reference: "مرجع المكتب", title: "الموضوع", client_id: "الموكل",
    practice_area: "المجال", court: "المحكمة", court_file_no: "رقم الملف بالمحكمة", status: "الحالة",
    lead_lawyer: "المحامي المكلف", opened_on: "تاريخ الفتح", closed_on: "تاريخ الإغلاق", matter_id: "الملف",
    contact_id: "الشخص", role: "الصفة", due_on: "تاريخ الاستحقاق", assignee: "المكلف", work_date: "التاريخ",
    minutes: "المدة (بالدقائق)", description: "الوصف", subject: "موضوع الفحص", doc_date: "تاريخ الوثيقة", file_name: "الملف", size: "الحجم", current_version: "النسخة", held_on: "التاريخ", at_time: "الساعة (مثال 09:30)", room: "القاعة", outcome: "ما راج في الجلسة / النتيجة", name: "الاسم", legal_basis: "السند القانوني", amount: "المدة", unit: "الوحدة", working_days: "أيام العمل فقط", approved_by: "صادق عليه (اسم المحامي)", rule_id: "قاعدة احتساب الأجل", starts_on: "تاريخ بداية الأجل (التبليغ…)", day: "اليوم", decision: "القرار", decision_note: "التعليل", parties: "الأطراف",
    label: "البيان", money: "المبلغ (بالدرهم)", agreed_on: "تاريخ الاتفاق", paid_on: "تاريخ الأداء", method: "طريقة الأداء", payer: "المؤدي", spent_on: "التاريخ", billable: "يسترد من الموكل",
  },
  fr: {
    kind: "Type", name_ar: "Nom en arabe", name_latin: "Nom en lettres latines", id_type: "Type de pièce",
    id_number: "N° de pièce", phone: "Téléphone", email: "E-mail", address: "Adresse", city: "Ville",
    notes: "Notes", is_client: "Client", reference: "Référence cabinet", title: "Objet", client_id: "Client",
    practice_area: "Domaine", court: "Juridiction", court_file_no: "N° de dossier au tribunal", status: "Statut",
    lead_lawyer: "Avocat responsable", opened_on: "Date d'ouverture", closed_on: "Date de clôture", matter_id: "Dossier",
    contact_id: "Personne", role: "Qualité", due_on: "Échéance", assignee: "Responsable", work_date: "Date",
    minutes: "Durée (minutes)", description: "Description", subject: "Objet de la vérification", doc_date: "Date du document", file_name: "Fichier", size: "Taille", current_version: "Version", held_on: "Date", at_time: "Heure (ex. 09:30)", room: "Salle", outcome: "Déroulement / résultat", name: "Nom", legal_basis: "Fondement juridique", amount: "Durée", unit: "Unité", working_days: "Jours ouvrables uniquement", approved_by: "Approuvée par (avocat)", rule_id: "Règle de calcul du délai", starts_on: "Point de départ (notification…)", day: "Jour", decision: "Décision", decision_note: "Motif", parties: "Parties",
    label: "Libellé", money: "Montant (DH)", agreed_on: "Date de l'accord", paid_on: "Date du paiement", method: "Mode de paiement", payer: "Payé par", spent_on: "Date", billable: "À rembourser par le client",
  },
};

const choices: Record<Lang, Dict> = {
  ar: {
    person: "شخص ذاتي", organization: "شخص معنوي (شركة، مؤسسة)",
    cin: "البطاقة الوطنية", passport: "جواز السفر", residence: "بطاقة الإقامة", rc: "السجل التجاري", ice: "المعرف الموحد للمقاولة", other: "أخرى",
    family: "قانون الأسرة", "real-estate": "القانون العقاري", compensation: "دعاوى التعويض", criminal: "القانون الجنائي",
    labor: "قانون الشغل", commercial: "القانون التجاري", corporate: "قانون الشركات", civil: "القانون المدني",
    administrative: "المنازعات الإدارية", arbitration: "التحكيم والوساطة", digital: "القانون الرقمي", diaspora: "الجالية المغربية",
    open: "مفتوح", pending: "معلّق", closed: "مغلق",
    client: "موكل", adverse: "خصم", adverse_counsel: "محامي الخصم", third_party: "طرف ثالث", witness: "شاهد", expert: "خبير",
    todo: "للإنجاز", done: "منجز",
    hearing: "جلسة", expertise: "خبرة", meeting: "موعد", scheduled: "مقررة", held: "انعقدت", postponed: "مؤجلة", cancelled: "ملغاة", days: "أيام", months: "أشهر",
    cash: "نقداً", cheque: "شيك", transfer: "تحويل بنكي", card: "بطاقة بنكية",
    filing: "رسوم المقال أو الدعوى", notification: "التبليغ", bailiff: "المفوض القضائي", copies: "النسخ والصور", stamps: "التنبر والطوابع", travel: "التنقل", translation: "الترجمة",
    rent: "الكراء", utilities: "الماء والكهرباء", secretary: "أجرة الكاتبة", supplies: "لوازم المكتب", phone: "الهاتف والإنترنت", taxes: "الضرائب والرسوم", bar_dues: "واجبات الهيئة", maintenance: "الصيانة والإصلاح",
    pleading: "مذكرة أو مقال", judgment: "حكم أو قرار", evidence: "وسيلة إثبات", contract: "عقد", correspondence: "مراسلة", power_of_attorney: "وكالة", identity: "وثيقة هوية", invoice: "فاتورة",
  },
  fr: {
    person: "Personne physique", organization: "Personne morale (société…)",
    cin: "CIN", passport: "Passeport", residence: "Carte de séjour", rc: "Registre de commerce", ice: "ICE", other: "Autre",
    family: "Droit de la famille", "real-estate": "Immobilier", compensation: "Indemnisation", criminal: "Pénal",
    labor: "Droit du travail", commercial: "Commercial", corporate: "Sociétés", civil: "Civil",
    administrative: "Administratif", arbitration: "Arbitrage et médiation", digital: "Numérique", diaspora: "MRE",
    open: "Ouvert", pending: "En attente", closed: "Clôturé",
    client: "Client", adverse: "Partie adverse", adverse_counsel: "Avocat adverse", third_party: "Tiers", witness: "Témoin", expert: "Expert",
    todo: "À faire", done: "Fait",
    hearing: "Audience", expertise: "Expertise", meeting: "Rendez-vous", scheduled: "Prévue", held: "Tenue", postponed: "Renvoyée", cancelled: "Annulée", days: "jours", months: "mois",
    cash: "Espèces", cheque: "Chèque", transfer: "Virement", card: "Carte bancaire",
    filing: "Frais de requête / d'action", notification: "Notification", bailiff: "Commissaire judiciaire", copies: "Copies", stamps: "Timbres", travel: "Déplacement", translation: "Traduction",
    rent: "Loyer", utilities: "Eau et électricité", secretary: "Salaire de la secrétaire", supplies: "Fournitures de bureau", phone: "Téléphone et Internet", taxes: "Impôts et taxes", bar_dues: "Cotisations du barreau", maintenance: "Entretien et réparations",
    pleading: "Mémoire ou requête", judgment: "Jugement ou arrêt", evidence: "Pièce justificative", contract: "Contrat", correspondence: "Correspondance", power_of_attorney: "Procuration", identity: "Pièce d'identité", invoice: "Facture",
  },
};

const validation: Record<Lang, Dict> = {
  ar: {
    required: "هذه الخانة إجبارية.", invalid: "القيمة غير صحيحة.", invalid_choice: "اختيار غير صالح.", invalid_date: "تاريخ غير صحيح.",
    too_long: "النص طويل جداً.", out_of_range: "القيمة خارج الحدود المسموحة.", not_found: "العنصر المختار غير موجود.",
    duplicate: "هذا الشخص مضاف بنفس الصفة.", protected: "لا يمكن تعديل أو حذف هذا السجل.", empty: "الملف فارغ.", before_start: "تاريخ الأجل قبل تاريخ بدايته.", before_opened: "تاريخ الإغلاق قبل تاريخ الفتح.", unknown_field: "خانة غير معروفة.",
  },
  fr: {
    required: "Champ obligatoire.", invalid: "Valeur invalide.", invalid_choice: "Choix invalide.", invalid_date: "Date invalide.",
    too_long: "Texte trop long.", out_of_range: "Valeur hors limites.", not_found: "Élément introuvable.",
    duplicate: "Cette personne est déjà ajoutée avec cette qualité.", protected: "Cet enregistrement ne peut être ni modifié ni supprimé.", empty: "Le fichier est vide.", before_start: "L'échéance précède le point de départ.", before_opened: "Clôture antérieure à l'ouverture.", unknown_field: "Champ inconnu.",
  },
};

export const fieldLabel = (lang: Lang, f: string) => fields[lang][f] ?? f;
export const choiceLabel = (lang: Lang, c: string) => choices[lang][c] ?? c;
export const validationText = (lang: Lang, code: string) => validation[lang][code] ?? validation[lang].invalid;
