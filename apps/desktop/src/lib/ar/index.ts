import { on } from "../platform";
import { away, Here, here, vault } from "./computer";

import { assistants } from "./assistants";
import { chat } from "./chat";
import { config } from "./config";
import { effort, effortFailures } from "./effort";
import { format } from "./format";
import { library } from "./library";
import { news } from "./news";
import { panel } from "./panel";
import { name as isolate, plural } from "./plural";
import { prompts } from "./prompts";
import { routines } from "./routines";
import { today } from "./today";
import { review } from "./review";
import { security } from "./security";
import { pulls } from "./pulls";
import { services } from "./services";
import { shell } from "./shell";
import { usage } from "./usage";
import { voice } from "./voice";
import { weight, weightFailures } from "./weight";
import { issueFailures, issues } from "./issues";
import { pointFailures, points } from "./points";
import { search, searchFailures } from "./search";

const failures: Record<string, { what: string; fix: string }> = {
  unreachable: {
    what: "الخادم لا يستجيب",
    fix: "تحقق من العنوان والمنفذ ومن اتصالك بالإنترنت، ثم أعد المحاولة.",
  },
  connection_refused: {
    what: "الخادم يرفض الاتصال",
    fix: "لا توجد خدمة SSH تستمع على هذا المنفذ. تحقق من المنفذ، ومن تفعيل SSH على هذا الجهاز.",
  },
  unknown_host: {
    what: "تعذّر العثور على هذا العنوان",
    fix: "تحقق من العنوان، أو استخدم عنوان IP للجهاز.",
  },
  ssh_failed: {
    what: "فشل اتصال SSH",
    fix: "تأكد من أن العنوان والمنفذ يخصان خادم SSH.",
  },
  ssh_interrupted: {
    what: "انقطع اتصال SSH",
    fix: "تحقق من اتصالك بالإنترنت، ثم أعد المحاولة.",
  },
  host_key_changed: {
    what: "تغيرت هوية الخادم",
    fix: "إذا أُعيد تثبيته للتو، فأزله من Merja ثم أضفه من جديد. وإلا فلا تتابع، فقد ينتحل أحدهم هويته.",
  },
  password_refused: {
    what: "رُفض اسم المستخدم أو كلمة المرور",
    fix: "تحقق من المستخدم وكلمة المرور، ثم أعد المحاولة.",
  },
  password_disabled: {
    what: "هذا الخادم لا يقبل كلمات المرور",
    fix: "اتصل بمفتاح SSH.",
  },
  second_factor: {
    what: "هذا الخادم يطلب رمزًا ثانيًا",
    fix: "لا يدعم Merja ذلك بعد. اتصل بمفتاح SSH.",
  },
  key_refused: {
    what: "الخادم يرفض مفتاح SSH هذا",
    fix: "اختر مفتاحًا آخر، أو اتصل بكلمة مرور إذا كان الخادم يقبلها.",
  },
  key_unreadable: {
    what: "هذا الملف ليس مفتاح SSH خاصًا قابلًا للقراءة",
    fix: `اختر الملف الذي لا يحمل اللاحقة “${isolate(".pub")}”، مثل “${isolate("id_ed25519")}”.`,
  },
  key_passphrase_needed: { what: "هذا المفتاح محمي", fix: "أدخل عبارة المرور الخاصة به." },
  key_passphrase_wrong: {
    what: "رُفضت عبارة المرور",
    fix: "تحقق من عبارة مرور المفتاح، ثم أعد المحاولة.",
  },
  dedicated_key_refused: {
    what: "الخادم لا يقبل الاتصال بالمفتاح",
    fix: `يحتاج Merja إلى ذلك كي لا يحتفظ بكلمة مرورك. فعّل “${isolate("PubkeyAuthentication")}” على الخادم، ثم أعد المحاولة.`,
  },
  auth_timeout: {
    what: "الخادم ينتظر الموافقة",
    fix: "مع Tailscale SSH، افتح الرابط الظاهر في التفاصيل التقنية، ثم أعد المحاولة.",
  },
  no_shell: {
    what: "لا يمكن لهذا الحساب تنفيذ الأوامر",
    fix: "استخدم حسابًا له طرفية، وهو الحساب الذي تدير به مشاريعك.",
  },
  unsupported_system: {
    what: "هذا الخادم غير متوافق",
    fix: "يعمل Merja على Linux، بمعالج x86-64 أو ARM بمعمارية 64 بت.",
  },
  agent_not_bundled: {
    what: "الوكيل مفقود من هذا الإصدار من Merja",
    fix: "أعد تثبيت التطبيق، ثم استأنف الإعداد.",
  },
  send_failed: {
    what: "فشل إرسال الوكيل",
    fix: "تحقق من المساحة الخالية على قرص الخادم ومن اتصالك، ثم أعد المحاولة.",
  },
  send_damaged: {
    what: "الملف الذي استلمه الخادم غير مكتمل",
    fix: "أعد التثبيت. لم يُشغَّل أي شيء.",
  },
  install_failed: {
    what: "تعذّر تشغيل الوكيل",
    fix: "راجع التفاصيل التقنية وأصلح السبب، ثم أعد التثبيت.",
  },
  tunnel_forbidden: {
    what: "الخادم يمنع أنفاق SSH",
    fix: `اسمح بالخيار “${isolate("AllowTcpForwarding")}” في إعدادات SSH على الخادم، أو استخدم Tailscale.`,
  },
  agent_unreachable: {
    what: "الوكيل لا يستجيب",
    fix: "يعيد Merja المحاولة. إذا طال الأمر، فتأكد من أن الخادم يعمل.",
  },
  app_unreachable: {
    what: "توقف هذا التطبيق عن الاستجابة",
    fix: "أعد تشغيله على الخادم، ثم أعد المحاولة.",
  },
  local_port_unavailable: {
    what: `لا يوجد منفذ شاغر على ${here}`,
    fix: `أغلق أحد تطبيقات التطوير المفتوحة على ${here}، ثم أعد المحاولة.`,
  },
  agent_missing: {
    what: "الوكيل غير مثبّت على هذا الخادم",
    fix: "أعد إعداد الخادم.",
  },
  known_host_changed: {
    what: `يعرف ${Here} خادمًا آخر على هذا العنوان`,
    fix: `هويته تختلف عن الهوية المحفوظة في ${isolate("~/.ssh/known_hosts")}. إذا أُعيد تثبيته للتو، فأزل هذا العنوان من الملف بالأمر “${isolate("ssh-keygen -R")}”، ثم أعد المحاولة. وإلا فلا تتابع.`,
  },
  response_too_large: {
    what: "أرسل الخادم ردًا طويلًا بشكل غير معتاد",
    fix: "رفضه Merja. إذا تكرر ذلك، فافحص هذا الخادم.",
  },
  certificate_changed: {
    what: "تغيرت هوية الوكيل",
    fix: "إذا أُعيد تثبيته للتو، فأزل الخادم من الإعدادات ثم أضفه من جديد. وإلا فلا تتابع.",
  },
  unauthorized: {
    what: "لم يعد هذا الجهاز مصرحًا له",
    fix: "أعد إعداد الخادم للتصريح له من جديد.",
  },
  token_missing: {
    what: `بيانات الوصول إلى الخادم غير موجودة في ${vault}`,
    fix: "أعد إعداد الخادم.",
  },
  phone_needs_tailscale: {
    what: "يتعذّر على iPhone الوصول إلى هذا الخادم",
    fix: "ثبّت Tailscale على الخادم وعلى iPhone واتصل فيهما بالحساب نفسه، ثم أعد المحاولة.",
  },
  secrets_failed: {
    what: on(
      "سلسلة المفاتيح على الـ Mac ترفض الوصول",
      "إدارة بيانات الاعتماد في Windows ترفض الوصول",
    ),
    fix: on(
      "ألغِ قفلها واسمح لـ Merja، ثم أعد المحاولة.",
      "سجّل الخروج من Windows ثم سجّل الدخول من جديد، وأعد المحاولة.",
    ),
  },
  secrets_damaged: {
    what: `تتعذّر قراءة بيانات الوصول المحفوظة في ${vault}`,
    fix: "أزل هذا الخادم من Merja، ثم أضفه من جديد.",
  },
  offline: {
    what: "الخادم غير متصل",
    fix: "سيصبح الإجراء متاحًا فور عودة الاتصال.",
  },
  command_timeout: {
    what: "يستغرق الخادم وقتًا طويلًا للرد",
    fix: "أعد المحاولة بعد لحظات.",
  },
  verify_timeout: {
    what: "لم تستجب الطرفية التجريبية في الوقت المحدد",
    fix: "قد يكون الخادم مثقلًا جدًا. أعد الفحص.",
  },
  verify_not_resumed: {
    what: "لم تُستأنف الطرفية التجريبية من الموضع الصحيح",
    fix: "أعد الفحص. إذا تكرر الفشل، فأعد تثبيت الوكيل.",
  },
  verify_mismatch: {
    what: "هناك أسطر مفقودة بعد الاستئناف",
    fix: "أعد الفحص. إذا تكرر الفشل، فأعد تثبيت الوكيل.",
  },
  verify_cut: { what: "أُغلقت الطرفية التجريبية قبل الأوان", fix: "أعد الفحص." },
  uninstall_failed: {
    what: "تعذّرت إزالة الوكيل",
    fix: "راجع التفاصيل التقنية، ثم أعد المحاولة.",
  },
  tmux_missing: {
    what: "تعذّر العثور على محرك الطرفيات",
    fix: "أعد تثبيت الوكيل من الإعدادات.",
  },
  curl_missing: {
    what: `${isolate("curl")} غير مثبّت على الخادم`,
    fix: "يلزم لتنزيل أدوات الذكاء الاصطناعي. اطلب من مسؤول الخادم تثبيته.",
  },
  tool_not_installed: {
    what: "هذه الأداة غير مثبّتة على الخادم",
    fix: "ثبّتها من أدوات الذكاء الاصطناعي.",
  },
  tool_updating: { what: "يجري تحديث هذه الأداة", fix: "أعد المحاولة بعد لحظات." },
  account_not_found: {
    what: "أُزيل هذا الحساب من Merja",
    fix: "أضفه من جديد، أو أغلق الجلسة التي تستخدمه.",
  },
  update_elsewhere: {
    what: "لم يثبّت Merja هذه النسخة",
    fix: "حدّثها بالأمر الذي استُخدم لتثبيتها.",
  },
  unknown_assistant: {
    what: "لم يعد Merja يوفر هذه الأداة",
    fix: "لا يزال بإمكانك استخدامها في طرفية على الخادم.",
  },
  mcp_not_found: {
    what: "لم يعد خادم MCP هذا ضمن إعداداتك",
    fix: "أعد فحص الاتصالات لتحديث القائمة.",
  },
  security_unavailable: {
    what: "يتعذّر على Merja تطبيق هذه الإعدادات هنا",
    fix: "فهي تتطلب Debian أو Ubuntu، وحسابًا له صلاحيات المسؤول.",
  },
  session_not_found: {
    what: "لم تعد هذه الجلسة موجودة",
    fix: "أُنهيت، ربما من جهاز آخر.",
  },
  recap_unavailable: {
    what: "لا يمكن لهذه الجلسة إعداد ملخص متابعة",
    fix: "افتح محادثة مع أداة ذكاء اصطناعي.",
  },
  recap_empty: {
    what: "لا يوجد ما يمكن تلخيصه بعد",
    fix: "اكتب طلبك الأول، ثم أعد المحاولة.",
  },
  topic_not_found: {
    what: "لم يعد هذا الاقتراح موجودًا",
    fix: "سبق البت فيه، هنا أو على جهاز آخر.",
  },
  session_starting: {
    what: "الجلسة ليست جاهزة بعد",
    fix: "انتظر لحظة، أو انظر إلى الطرفية، فقد تكون الأداة تطرح فيها سؤالًا.",
  },
  request_closed: {
    what: "سبق الرد على هذا الطلب",
    fix: "بُتّ فيه من الطرفية أو من جهاز آخر.",
  },
  request_pending: {
    what: "هناك سؤال بانتظار ردّك",
    fix: "أجب عنه قبل إرسال رسالة جديدة.",
  },
  terminal_only: {
    what: "هذا الطلب يُعالج في الطرفية",
    fix: "افتح طرفية الجلسة.",
  },
  conversation_ambiguous: {
    what: "قد تعود هذه الطرفية إلى أكثر من محادثة",
    fix: "لا يلجأ Merja إلى التخمين. تابع في الطرفية.",
  },
  message_left: {
    what: "ظهر طلب أثناء كتابة رسالتك",
    fix: "بقيت رسالتك في الطرفية دون إرسال. افتح الطرفية لإرسالها أو مسحها.",
  },
  route_not_found: {
    what: "وكيل هذا الخادم لا يستطيع القيام بذلك بعد",
    fix: "حدّثه من الإعدادات، ثم أعد المحاولة.",
  },
  invalid_image: {
    what: "لا يمكن إرفاق هذه الصورة",
    fix: "يقبل Merja صور PNG وJPEG وGIF وWebP.",
  },
  too_many_images: {
    what: "عشر صور على الأكثر في الرسالة الواحدة",
    fix: "أرسل بقية الصور في رسالة أخرى.",
  },
  not_a_git_repository: {
    what: "هذا المشروع لا يتتبعه Git",
    fix: "تتطلب نسخة العمل مستودع Git فيه إيداع واحد على الأقل.",
  },
  no_commit: {
    what: "لا يحتوي هذا المشروع على أي إيداع بعد",
    fix: "أنشئ الإيداع الأول، أو اعمل في المجلد نفسه.",
  },
  invalid_copy_name: {
    what: "هذا الاسم لا يصلح لنسخة",
    fix: "يلزم حرف أو رقم واحد على الأقل.",
  },
  branch_in_use: {
    what: "هذا الفرع مفتوح بالفعل في مجلد آخر",
    fix: "اختر اسمًا آخر للنسخة.",
  },
  copy_failed: { what: "رفض Git العملية", fix: "التفاصيل أدناه واردة من Git." },
  copy_not_found: { what: "لم تعد هذه النسخة موجودة", fix: "ستتحدث القائمة بعد لحظات." },
  copy_in_use: { what: "هناك جلسة مفتوحة في هذه النسخة", fix: "أنهها، ثم أعد المحاولة." },
  copy_has_changes: {
    what: "تحتوي هذه النسخة على عمل غير مودَع",
    fix: "أودعه أو تجاهله، ثم أعد المحاولة.",
  },
  copy_has_commits: {
    what: "تحتوي هذه النسخة على إيداعات لا تنتمي إلى أي فرع",
    fix: "أنشئ فرعًا في هذا الموضع، ثم أعد المحاولة.",
  },
  copy_has_processes: {
    what: "لا تزال هناك برامج تعمل في هذه النسخة",
    fix: "أوقفها، ثم أعد المحاولة.",
  },
  branch_exists: {
    what: "يوجد فرع بهذا الاسم",
    fix: "اختر اسمًا آخر للنسخة.",
  },
  folder_exists: {
    what: "يوجد مجلد بهذا الاسم",
    fix: "اختر اسمًا آخر للنسخة.",
  },
  base_not_found: {
    what: "تعذّر العثور على فرع البداية",
    fix: "تحقق من اسمه أو اختر فرعًا آخر.",
  },
  invalid_base: {
    what: "اسم فرع البداية هذا غير صالح",
    fix: `أدخل اسم فرع، مثل ${isolate("main")} أو ${isolate("origin/main")}.`,
  },
  fetch_failed: {
    what: "تعذّرت قراءة المستودع البعيد",
    fix: "لم يُنشأ أي شيء. تحقق من الاتصال ومن بيانات اعتماد Git على الخادم.",
  },
  invalid_color: { what: "هذا اللون غير صالح", fix: `يُكتب بالصيغة ${isolate("#rrggbb")}.` },
  invalid_label: {
    what: "الاسم أو الملاحظة أطول من اللازم",
    fix: "80 حرفًا على الأكثر للاسم، و2000 للملاحظة.",
  },
  labels_unreadable: {
    what: "يتعذّر حفظ الأسماء والألوان",
    fix: `تتعذّر قراءة ملف ${isolate("projects.json")} على الخادم. أصلحه، ثم أعد المحاولة.`,
  },
  changes_moved: {
    what: "تغيرت الملفات بعد قراءتك لها",
    fix: "لم يُودَع أي شيء. راجعها من جديد، ثم أعد المحاولة.",
  },
  commit_refused: {
    what: "رُفض الإيداع",
    fix: "لم يُودَع أي شيء. إليك رد Git:",
  },
  commit_too_slow: {
    what: "يستغرق الإيداع وقتًا طويلًا",
    fix: "لم تنته فحوصات المشروع خلال خمس دقائق. لم يُودَع أي شيء.",
  },
  git_identity_missing: {
    what: "لا يعرف Git الاسم الذي يودِع به",
    fix: `في طرفية على الخادم، نفّذ “${isolate("git config --global user.name")}” متبوعًا باسمك، ثم “${isolate("git config --global user.email")}” متبوعًا بعنوان بريدك.`,
  },
  invalid_message: {
    what: "رسالة الإيداع غير صالحة",
    fix: "اكتب جملة تصف ما تغيره هذه التعديلات.",
  },
  merge_in_progress: {
    what: "هناك دمج لم يكتمل",
    fix: "أكمله في الطرفية، أو اطلب ذلك من الوكيل.",
  },
  no_files: { what: "لم يُحدَّد أي ملف", fix: "حدّد ملفًا واحدًا على الأقل لإيداعه." },
  team_unavailable: { what: "لا يمكن لهذه الأداة قيادة فريق", fix: "اختر Claude Code أو Codex." },
  queue_full: {
    what: "قائمة التالي ممتلئة",
    fix: "أزل بعضها، أو انتظر إرسال الأولى.",
  },
  queue_sending: {
    what: "يجري إرسال هذا الطلب",
    fix: "سيظهر في المحادثة بعد لحظات.",
  },
  queued_message_not_found: {
    what: "سبق إرسال هذا الطلب",
    fix: "انظر إلى المحادثة، فهو يظهر فيها.",
  },
  image_not_found: {
    what: "إحدى الصور المرفقة لم تعد على الخادم",
    fix: "أزلها، ثم أرفقها من جديد.",
  },
  mic_denied: {
    what: "لا يملك Merja إذن استخدام الميكروفون",
    fix: on(
      "اسمح به في إعدادات النظام، الخصوصية والأمن، الميكروفون، ثم أعد المحاولة.",
      "اسمح به في الإعدادات، الخصوصية والأمان، الميكروفون، ثم أعد المحاولة.",
    ),
  },
  mic_missing: {
    what: `لا يوجد ميكروفون على ${here}`,
    fix: "وصّل ميكروفونًا أو سماعة رأس، ثم أعد المحاولة.",
  },
  mic_failed: {
    what: "تعذّر فتح الميكروفون",
    fix: "أغلق التطبيقات الأخرى التي تستخدمه، ثم أعد المحاولة.",
  },
  nothing_heard: {
    what: "لم يُسمع أي شيء",
    fix: on(
      "تحقق من الميكروفون المحدد في إعدادات النظام، الصوت، ثم تكلم من مسافة أقرب.",
      "تحقق من الميكروفون المحدد في الإعدادات، النظام، الصوت، ثم تكلم من مسافة أقرب.",
    ),
  },
  voice_not_set: {
    what: "لم تُحدَّد أي خدمة إملاء",
    fix: "اختر خدمة من قسم الإملاء في الإعدادات.",
  },
  voice_bad_url: {
    what: "لا يمكن استخدام هذا العنوان",
    fix: `أدخل عنوانًا كاملًا، مثل ${isolate("http://127.0.0.1:8080")}.`,
  },
  voice_not_encrypted: {
    what: "هذا العنوان غير مشفّر",
    fix: "دون https، لا يقبل Merja إلا خادمك وشبكته المحلية وTailscale.",
  },
  voice_key_missing: {
    what: "تتطلب هذه الخدمة مفتاحًا",
    fix: "أنشئه في موقع الخدمة، ثم الصقه هنا.",
  },
  voice_key_refused: {
    what: "الخدمة ترفض هذا المفتاح",
    fix: "تأكد من أنه كامل ومفعّل ومُنشأ لواجهة API.",
  },
  voice_not_found: {
    what: "لا توجد خدمة تفريغ على هذا العنوان",
    fix: "تحقق من المنفذ، ومن اسم النموذج إن كان مُدخلًا.",
  },
  voice_too_long: {
    what: "هذا التسجيل أطول من اللازم",
    fix: "أملِ على دفعات، خمس دقائق على الأكثر لكل منها.",
  },
  voice_limited: {
    what: "ترفض الخدمة تنفيذ المزيد حاليًا",
    fix: "تحقق من رصيد حسابك لديها، أو انتظر قليلًا.",
  },
  voice_failed: {
    what: "فشلت خدمة الإملاء",
    fix: "أعد المحاولة. إذا استمر ذلك، فراجع صفحة حالة الخدمة.",
  },
  voice_unreachable: {
    what: "خدمة الإملاء لا تستجيب",
    fix: "يستدعيها Merja من خادمك، فتأكد من أنها تعمل وأن الخادم يستطيع الوصول إليها.",
  },
  voice_too_slow: {
    what: "يستغرق التفريغ وقتًا طويلًا",
    fix: "قلّل مدة الإملاء، أو اختر نموذجًا أخف على خادم التفريغ.",
  },
  voice_unreadable: {
    what: "ردّت الخدمة بشيء غير النص",
    fix: "تأكد من أن العنوان يؤدي إلى خدمة تفريغ.",
  },
  invalid_audio: { what: "تتعذّر قراءة هذا التسجيل", fix: "أعد الإملاء." },
  chat_unavailable: {
    what: "المحادثة غير متاحة لهذه الجلسة",
    fix: "تابع في الطرفية، فالجلسة فيها سليمة.",
  },
  tool_closed: {
    what: "الأداة مغلقة في هذه الجلسة",
    fix: "أعد فتح الجلسة لمتابعة المحادثة.",
  },
  session_running: {
    what: "لا يزال هناك برنامج يعمل في هذه الطرفية",
    fix: "أنهِ البرنامج، ثم أعد فتح الجلسة.",
  },
  session_busy: {
    what: "الجلسة لا تزال تعمل",
    fix: "انتظر حتى تنتهي، أو أجب عن سؤالها، ثم أعد المحاولة.",
  },
  same_account: { what: "الجلسة تستخدم هذا الحساب بالفعل", fix: "اختر حسابًا آخر." },
  account_logged_out: {
    what: "هذا الحساب مسجّل الخروج",
    fix: "سجّل الدخول إليه من جديد في الإعدادات، ضمن أدوات الذكاء الاصطناعي، ثم أعد المحاولة.",
  },
  conversation_diverged: {
    what: "استمرت المحادثة بشكل منفصل في الحساب الآخر",
    fix: "لن يكتب Merja فوقها. ستحتفظ الجلسة بحسابها الحالي.",
  },
  wrong_account: {
    what: "هذا الحساب لا يصلح لهذه الجلسة",
    fix: "اختر حسابًا للأداة نفسها.",
  },
  session_interrupted: { what: "هذه الجلسة متوقفة", fix: "أعد فتحها للمتابعة." },
  invalid_source: {
    what: "هذا العنوان لا يشير إلى مستودع GitHub",
    fix: `الصق عنوان صفحة المستودع، مثل ${isolate("https://github.com/anthropics/skills")}.`,
  },
  bank_not_found: {
    what: "تعذّر العثور على هذا المستودع",
    fix: "تحقق من العنوان. لا يمكن قراءة المستودعات الخاصة.",
  },
  bank_unreachable: {
    what: "GitHub لا يستجيب",
    fix: "تعذّر على خادمك الوصول إليه. أعد المحاولة بعد قليل.",
  },
  bank_slow: {
    what: "يستغرق التنزيل وقتًا أطول من المتوقع",
    fix: "التنزيل مستمر على خادمك. أعد المحاولة بعد قليل.",
  },
  bank_empty: {
    what: "لا يحتوي هذا المستودع على أي مهارة",
    fix: `المهارة مجلد فيه ملف ${isolate("SKILL.md")}. جرّب مستودعًا آخر.`,
  },
  bank_too_big: {
    what: "هذا المستودع أكبر من اللازم",
    fix: "يتوقف Merja عند 300 م.ب، كي لا يملأ خادمك.",
  },
  git_missing: {
    what: "Git غير موجود على خادمك",
    fix: "يستخدمه Merja لقراءة مستودعات المهارات. ثبّته من الإعدادات، ضمن أدوات الذكاء الاصطناعي.",
  },
  preview_expired: {
    what: "تغيرت هذه المهارة للتو",
    fix: "أغلق هذه النافذة وافتحها من جديد لعرض الإصدار الحالي.",
  },
  invalid_skill: {
    what: "بنية هذه المهارة غير سليمة",
    fix: "على صاحبها إصلاحها. لم يُثبَّت أي شيء.",
  },
  unsafe_skill: {
    what: "يرفض Merja هذه المهارة",
    fix: "تحتوي على روابط أو ملفات قد تعمل خارج مجلدها. لم يُثبَّت أي شيء.",
  },
  skill_too_big: {
    what: "هذه المهارة أكبر من اللازم",
    fix: "يتوقف Merja عند 500 ملف و25 م.ب. لم يُثبَّت أي شيء.",
  },
  skill_exists: {
    what: "توجد مهارة أخرى بهذا الاسم",
    fix: "لم يمسّها Merja. أعد تسمية مهارتك أو أزلها على الخادم، ثم أعد المحاولة.",
  },
  skill_modified: {
    what: "عُدّلت هذه المهارة على الخادم",
    fix: "لم يمسّها Merja. أغلق هذه النافذة وأعد فتحها لتقرر.",
  },
  no_tool: { what: "لم تُحدَّد أي أداة", fix: "اختر Claude Code أو Codex، ثم أعد المحاولة." },
  outside_home: {
    what: "مجلد المهارات يؤدي إلى خارج مجلدك الشخصي",
    fix: "لا يكتب Merja إلا داخل مجلدك الشخصي. تحقق من هذا الرابط على الخادم.",
  },
  finding_not_found: {
    what: "تغير هذا الإعداد في الأثناء",
    fix: "أُعيدت قراءة القائمة للتو. لم يُغيَّر أي شيء.",
  },
  finding_not_fixable: {
    what: "تلزم إزالة هذا الإعداد يدويًا",
    fix: "افتح طرفية وعدّل الملف المذكور.",
  },
  folder_not_found: {
    what: "هذا المجلد غير موجود على الخادم",
    fix: "تحقق من المسار، ثم أعد المحاولة.",
  },
  invalid_root: {
    what: "لا يصلح هذا المجلد لحفظ مشاريعك",
    fix: `اختر مجلدًا داخل مجلدك الشخصي، مثل ${isolate("~/projects")}.`,
  },
  invalid_clone_url: {
    what: "لم يُتعرَّف على عنوان المستودع هذا",
    fix: `استخدم عنوانًا مثل ${isolate("https://github.com/name/project")} أو ${isolate("git@github.com:name/project.git")}.`,
  },
  invalid_project_name: {
    what: "اسم المجلد هذا غير ممكن",
    fix: "استخدم حروفًا وأرقامًا ونقاطًا وشرطات.",
  },
  project_exists: { what: "يوجد مجلد بهذا الاسم", fix: "اختر اسمًا آخر." },
  account_exists: {
    what: "هذا الحساب مضاف بالفعل",
    fix: "اختر مجلد إعدادات آخر.",
  },
  github_tool_missing: {
    what: "أداة GitHub غير مثبّتة",
    fix: `ثبّت ${isolate("gh")} من شاشة طلبات السحب، ثم أعد المحاولة.`,
  },
  github_signed_out: {
    what: "يطلب GitHub تسجيل الدخول من جديد",
    fix: "سجّل الدخول من جديد من شاشة طلبات السحب.",
  },
  github_unreachable: {
    what: "GitHub لا يستجيب",
    fix: "اطّلع على حالة الخدمات، ثم أعد المحاولة بعد لحظات.",
  },
  github_rate_limited: {
    what: "يطلب GitHub منك الانتظار",
    fix: "أُرسلت طلبات كثيرة بهذا الحساب. أعد المحاولة بعد بضع دقائق.",
  },
  github_refused: {
    what: "رفض GitHub العملية",
    fix: "السبب مذكور في التفاصيل التقنية. لم يُغيَّر أي شيء.",
  },
  pull_changed: {
    what: "تغير طلب السحب في الأثناء",
    fix: "وصلت إيداعات جديدة. راجعه من جديد قبل المتابعة.",
  },
  pull_not_found: {
    what: "تعذّر العثور على طلب السحب هذا",
    fix: "أُزيل، أو أن حسابك على GitHub لا يملك حق الوصول إليه.",
  },
  not_on_github: {
    what: "هذا المشروع غير مرتبط بـ GitHub",
    fix: `يجب أن يكون مستودعه البعيد على ${isolate("github.com")}.`,
  },
  review_empty: {
    what: "مراجعتك فارغة",
    fix: "اكتب بضع كلمات توضح ما تنتظره.",
  },
  review_too_long: {
    what: "هذه الرسالة أطول مما يقبله GitHub",
    fix: "اختصرها، ثم أعد المحاولة.",
  },
  update_running: { what: "هناك تحديث قيد التنفيذ", fix: "انتظر حتى ينتهي." },
  update_timeout: {
    what: "لم يؤكد الوكيل اكتمال تحديثه",
    fix: "جلساتك مستمرة. تحقق من حالة الخادم بعد لحظات.",
  },
  update_check_failed: {
    what: "تعذّر على Merja البحث عن تحديثات",
    fix: "GitHub لا يستجيب، أو لا يعرض أي إصدار حاليًا. إصدارك الحالي يواصل العمل. أعد المحاولة لاحقًا.",
  },
  update_failed: {
    what: "تعذّر تثبيت التحديث",
    fix: "يبقى إصدارك الحالي كما هو. أعد المحاولة لاحقًا.",
  },
  agent_version_differs: {
    what: "على هذا الخادم إصدار آخر من الوكيل",
    fix: "لم يُمَس. أكّد الاستبدال لتغييره.",
  },
  agent_newer: {
    what: "وكيل هذا الخادم أحدث من هذا التطبيق",
    fix: `حدّث Merja على ${here}.`,
  },
  no_previous_version: {
    what: "لا يوجد إصدار سابق للرجوع إليه",
    fix: "يبقى الإصدار العامل كما هو.",
  },
  file_too_large: { what: "يتجاوز حجم هذا الملف 100 م.ب", fix: "أرفق ملفًا أصغر." },
  session_files_full: {
    what: "بلغت هذه الجلسة حد الملفات المرفقة",
    fix: "افتح جلسة جديدة لإرسال ملفات أخرى.",
  },
  too_many_files: { what: "الملفات أكثر مما تتسع له رسالة واحدة", fix: "أرفق عشرة على الأكثر." },
  file_not_found: { what: "لم يعد هذا الملف على الخادم", fix: "أرفقه من جديد." },
  upload_interrupted: {
    what: "لم يصل الملف كاملًا",
    fix: "تحقق من الاتصال، ثم أعد إرساله.",
  },
  ...routines.failures,
  ...prompts.failures,
  ...effortFailures,
  ...today.failures,
  ...pointFailures,
  ...searchFailures,
  ...issueFailures,
  ...weightFailures,
};

export const ar = {
  format,
  routines,
  prompts,
  today,

  /** Explication d’un échec, d’après son code. */
  failure: (code: string) =>
    failures[code] ?? {
      what: "فشلت العملية",
      fix: `أعد المحاولة. إذا تكرر ذلك، فدوّن الرمز “${isolate(code)}”.`,
    },

  common: {
    app: "Merja",
    cancel: "إلغاء",
    close: "إغلاق",
    retry: "إعادة المحاولة",
    copy: "نسخ",
    copied: "تم النسخ",
    copyCommand: "نسخ الأمر",
    technicalDetail: "التفاصيل التقنية",
    continue: "متابعة",
    back: "رجوع",
    later: "لاحقًا",
    loading: "جارٍ التحميل",
    unavailable: "غير متاح",
    /** Touches nommées sur un clavier de PC. Le Mac montre ses symboles. */
    keys: { shift: "Shift", enter: "Enter", esc: "Esc" },
    megabytes: (bytes: number) => `${Math.round(bytes / 1_048_576)} م.ب`,
  },

  setup: {
    title: "الإعداد",
    thisMac: Here,
    yourServer: "خادمك",
    backTo: (server: string) => `العودة إلى ${isolate(server)}`,
    steps: {
      place: "الجهاز",
      server: "الاتصال",
      network: "الشبكة",
      agent: "الوكيل",
      secure: "الأمان",
      tools: "أدوات الذكاء الاصطناعي",
      verify: "التحقق",
    },
    stepOf: (step: number, total: number) => `الخطوة ${step} من ${total}`,

    place: {
      title: "أين ستكون مشاريعك؟",
      intro: `سيواصل وكلاؤك العمل عليها هناك، حتى و${here} ${away}.`,
      vps: { title: "على VPS", body: "تستأجر خادمًا من مزود استضافة" },
      own: { title: "على جهاز أملكه", body: "كمبيوتر في المنزل أو في المكتب" },
      unsure: { title: "لا أعرف", body: "نختار معًا خادمًا مناسبًا" },
    },

    machine: {
      title: "لنجهّز جهازك",
      system: "ما النظام الذي يعمل عليه؟",
      linux: "Linux",
      mac: "macOS",
      where: "أين يوجد؟",
      here: `على الشبكة نفسها مع ${here}`,
      away: "في مكان آخر",
      tailscale: "هل Tailscale مثبّت؟",
      tailscaleHint: "يربط أجهزتك بشبكة خاصة أينما كنت.",
      notYet: "ليس بعد",
      onBoth: "على الجهازين",
      macLater: "لا يمكن لجهاز Mac استضافة وكلائك بعد",
      macLaterBody:
        "يعمل Merja على أجهزة Linux. أما Mac mini فيحتاج إلى إصدار من الوكيل لم يجهز بعد. وإلى ذلك الحين، يفي بالغرض VPS أو كمبيوتر يعمل بنظام Linux.",
      onThisMac: `على ${here}، ثبّت Tailscale وسجّل الدخول.`,
      download: "تنزيل Tailscale",
      onMachine: "على الجهاز، افتح طرفية. في Ubuntu أو Debian، الصق:",
      installs: (tailscale: boolean) =>
        `${tailscale ? "تثبّت هذه الأوامر الوصول عن بُعد وTailscale" : "يثبّت هذا الأمر الوصول عن بُعد"}. ستُطلب كلمة مرور الجهاز، ولن تظهر أثناء كتابتها.`,
      readLocal: "دوّن عنوان الجهاز. خذ أول عنوان يظهر.",
      readTailscale: "دوّن عنوان الجهاز على Tailscale.",
      localOnly: "دون Tailscale، لن يصل Merja إلى الجهاز إلا من هذه الشبكة. يمكنك إضافته لاحقًا.",
      next: "العنوان معي",
    },

    choose: {
      title: "ماذا تريد أن تفعل به؟",
      describe: "صف مشاريعك ببضع كلمات",
      example: "موقعان لورشتي، مع قاعدة بيانات وحجوزات",
      projects: "كم مشروعًا يجري العمل عليه في الوقت نفسه؟",
      count: { one: "مشروع واحد", few: "اثنان أو ثلاثة", many: "أربعة أو أكثر" },
      needs: "ما الذي ستحتاج إليه المشاريع؟",
      need: {
        database: "قاعدة بيانات أو Docker",
        browser: "اختبارات في متصفح حقيقي",
      },
      gpu: "خوادم VPS المعتادة بلا بطاقة رسومات",
      gpuBody:
        "يتطلب تشغيل نموذج ذكاء اصطناعي على الخادم نفسه جهازًا متخصصًا أغلى بكثير. ولا يحتاج Claude Code وCodex إلى ذلك.",
      advise: "عرض النصيحة",

      size: (size: number) => `اختر خادمًا بذاكرة ${size} غ.ب`,
      because: (
        cores: number,
        plan: { projects: "one" | "few" | "many"; database: boolean; browser: boolean },
      ) => {
        const count = {
          one: "مشروع واحد",
          few: "مشروعين أو ثلاثة",
          many: "أربعة مشاريع أو أكثر",
        };
        const extras = [plan.database && "قاعدة بيانات", plan.browser && "متصفح"];
        const list = extras.filter(Boolean).join(" و");
        return `تكفي للعمل على ${count[plan.projects]}${list ? ` مع ${list}` : ""}. يُنصح بمعالج فيه ${plural(cores, ["نواة واحدة", "نواتان", "أنوية", "نواة", "نواة"])}.`;
      },
      memory: "ذاكرة الخادم",
      gigabytes: (size: number) => `${size} غ.ب`,
      how: "كيف تُحسب هذه النصيحة",
      howBody:
        "يتطلب Claude Code ذاكرة لا تقل عن 4 غ.ب، ويوصي Codex بـ 8. وما زاد على ذلك فهو تقدير من Merja: نحو 2 غ.ب لكل مشروع مفتوح، إضافة إلى قاعدة البيانات والمتصفح، مع هامش احتياطي.",
      reading: "جارٍ قراءة الأسعار والمخزون",
      offers: "الخطط المناسبة",
      ranking: (count: number) =>
        `يقارن Merja بين ${plural(count, ["مزود استضافة واحد", "مزودَي استضافة", "مزودي استضافة", "مزود استضافة", "مزود استضافة"])}، لا بين جميع المزودين. الأسعار شاملة الضريبة، ومرتبة من الأرخص إلى الأغلى دون احتساب العروض الترويجية. الخطط النافدة في آخر القائمة.`,
      unpaid: "لا يتقاضى Merja أي مقابل عن هذه الروابط.",
      paid: "نتقاضى مقابلًا عن بعض الروابط. وهي مميَّزة ولا تغيّر الترتيب.",
      paidLink: "رابط مدفوع",
      specs: (
        offer: { vcpus: number; ram_gb: number; disk_gb: number; arm: boolean },
        advised: number,
      ) => [
        `${plural(offer.vcpus, offer.arm ? ["نواة ARM واحدة", "نواتا ARM", "أنوية ARM", "نواة ARM", "نواة ARM"] : ["نواة واحدة", "نواتان", "أنوية", "نواة", "نواة"])}${offer.vcpus < advised ? ` (الموصى به ${advised})` : ""}`,
        `ذاكرة ${offer.ram_gb} غ.ب`,
        `قرص ${offer.disk_gb} غ.ب`,
      ],
      stock: {
        available: "متوفرة",
        sold_out: "نفدت في أوروبا",
        unknown: "تحقق من توفرها في الموقع",
      },
      at: (regions: string[]) => `: ${isolate(regions.join("، "))}`,
      /** Villes que le cœur nomme en français et qui s’écrivent autrement ailleurs. */
      cities: { Varsovie: "وارسو", Limbourg: "ليمبورغ" } as Record<string, string>,
      monthly: (price: string) => `${isolate(price)} شهريًا`,
      noPrice: "السعر في الموقع",
      promotion: (price: string, then: string) => `${isolate(price)} ثم ${isolate(then)} شهريًا`,
      commitment: (months: number) =>
        `التزام لمدة ${plural(months, ["شهر واحد", "شهرين", "أشهر", "شهرًا", "شهر"])}`,
      free: "دون التزام",
      setup: (price: string) => `رسوم تفعيل ${isolate(price)}`,
      setupUnknown: "تحقق من رسوم التفعيل",
      readAt: (date: string) => `قُرئ السعر بتاريخ ${date}`,
      more: (count: number) =>
        `إظهار ${plural(count, ["خطة أخرى", "خطتين أخريين", "خطط أخرى", "خطة أخرى", "خطة أخرى"])}`,
      fewer: "إظهار خطط أقل",
      order: "عند الطلب",
      orderBody:
        "اختر Ubuntu 24.04 أو Debian 13، دون أي خيارات مدفوعة. احتفظ بعنوان IP وكلمة المرور اللذين سيرسلهما إليك المزود، فهما كل ما سيطلبه منك Merja.",
      bought: "خادمي جاهز",
      change: "تعديل إجاباتي",
    },

    server: {
      title: "اربط خادمك",
      intro: on(
        "ستكون مشاريعك ووكلاؤك عليه. يمكنك إغلاق هذا الـ Mac دون أن يتوقف شيء.",
        "ستكون مشاريعك ووكلاؤك عليه. يمكنك إيقاف تشغيل هذا الكمبيوتر دون أن يتوقف شيء.",
      ),
      host: "عنوان الخادم",
      hints: {
        vps: "عنوان IP أو الاسم الذي أعطاك إياه مزود الاستضافة",
        local: `العنوان الذي أظهره الأمر، مثل ${isolate("192.168.1.20")}`,
        tailscale: "العنوان الذي يعرضه Tailscale، ويبدأ بالرقم 100",
      },
      hostMissing: `أدخل العنوان، مثل ${isolate("203.0.113.10")}`,
      user: "المستخدم",
      userMissing: `أدخل اسم المستخدم، مثل ${isolate("root")} أو ${isolate("ubuntu")}`,
      port: "منفذ SSH",
      portInvalid: "بين 1 و65535",
      connect: "متابعة",
      change: "تعديل العنوان",
    },

    login: {
      title: (host: string) => `تسجيل الدخول إلى ${isolate(host)}`,
      fingerprint: "بصمة الخادم",
      knownHost: `يعرف ${Here} هذا الخادم من قبل.`,
      newHost: "هذا أول اتصال بهذا الخادم. إذا كان مزود الاستضافة يعرض بصمة، فقارنها قبل المتابعة.",
      method: "طريقة تسجيل الدخول",
      password: "كلمة المرور",
      passwordMissing: "أدخل كلمة المرور",
      passwordHint: `تُستخدم مرة واحدة ولا تُحفظ أبدًا. بعدها ينشئ Merja مفتاح SSH خاصًا به، ويُحفظ في ${vault}.`,
      key: "مفتاح SSH",
      keyAutomatic: `يجرّب Merja المفاتيح الموجودة على ${here}، من وكيل SSH أولًا ثم من المجلد ${isolate(on("~/.ssh", ".ssh"))}.`,
      keyFile: "اختيار ملف مفتاح",
      keyFileTitle: "اختيار مفتاح SSH خاص",
      keyAutomaticAgain: `استخدام المفاتيح الموجودة على ${here}`,
      passphrase: "عبارة مرور المفتاح",
      open: "تعرّف Tailscale على هويتك، فلا حاجة إلى كلمة مرور.",
      whatChanges: "ما يضيفه Merja إلى الخادم",
      keyLine: `سطر واحد في نهاية ${isolate("~/.ssh/authorized_keys")}، يُزال إذا ألغيت تثبيت Merja:`,
      submit: "اتصال",
    },

    network: {
      checking: "جارٍ فحص الشبكة",
      direct: "اتصال مباشر وخاص",
      directBody: `يربط Tailscale بين ${here} وخادمك. لا يُفتح أي منفذ على الإنترنت، ويُستأنف الاتصال فورًا عند تغيير الشبكة.`,
      tunnel: "سيمر Merja عبر اتصال SSH",
      tunnelBody:
        "يعمل كل شيء بهذه الطريقة. ومع Tailscale، وهو شبكة خاصة مجانية للاستخدام الشخصي، يصبح الاستئناف أسرع ويمكنك الاستغناء عن منفذ SSH العام.",
      thisMac: Here,
      server: "خادمك",
      connected: "متصل بـ Tailscale",
      stopped: "Tailscale مثبّت لكنه غير متصل",
      missing: "دون Tailscale",
      apart:
        "كلاهما متصل، لكن لا يصل أحدهما إلى الآخر. تأكد من أنهما يستخدمان حساب Tailscale نفسه.",
      installMac: "تنزيل Tailscale",
      openMac: `افتح Tailscale على ${here} وسجّل الدخول.`,
      serverCommands: "تُنفَّذ على الخادم بحساب مسؤول",
      checkAgain: "إعادة الفحص",
      continueTunnel: "المتابعة عبر SSH",
    },

    agent: {
      title: "ثبّت وكيل Merja",
      intro:
        "يُبقي هذا البرنامج جلساتك مفتوحة على الخادم. يُثبَّت في مجلدك الشخصي، دون صلاحيات المسؤول.",
      steps: {
        send: "إرسال الوكيل",
        install: "تثبيته وتشغيله",
        clean: "حذف الملف المرسل",
        check: "إنشاء الاتصال المشفّر",
      },
      size: (size: string) => `${isolate(size)}، مع التحقق منه عند الوصول`,
      show: "إظهار الأوامر كما هي",
      typed: "الأوامر التي ينفذها Merja",
      then: "ما يفعله برنامج التثبيت",
      submit: "تثبيت الوكيل",
      replaceTitle: "على الخادم إصدار آخر من الوكيل",
      replaceBody: (installed: string | null, proposed: string) =>
        `${installed ? `الإصدار المثبّت: ${isolate(installed)}.` : "الإصدار المثبّت غير معروف."} الإصدار الذي يقدّمه ${here}: ${isolate(proposed)}. لن يُستبدل شيء دون موافقتك، وستبقى جلساتك.`,
      replace: (version: string) => `الاستبدال بالإصدار ${isolate(version)}`,
      again: "إعادة التثبيت",
      undone: "أُعيد الخادم إلى حالته الأصلية.",
      done: "اكتمل تثبيت الوكيل",
      notes: {
        is_root: {
          title: "أنت تستخدم حساب root",
          body: "ستكون لوكلاء الذكاء الاصطناعي كل الصلاحيات على هذا الخادم، ويرفض بعضهم العمل بهذه الطريقة. الأفضل استخدام حساب عادي.",
        },
        no_systemd: {
          title: "لن يعيد الوكيل تشغيل نفسه بعد أي عطل",
          body: "ينقص هذا الخادم systemd، وهو البرنامج الذي يتولى ذلك عادة.",
        },
        git_missing: {
          title: "Git غير مثبّت",
          body: "لن تظهر فروع مشاريعك ولا التعديلات عليها.",
        },
        low_memory: {
          title: "الذاكرة أقل من 4 غ.ب",
          body: "قد لا يكفي ذلك Claude Code في المشاريع الكبيرة.",
        },
        low_disk: {
          title: "المساحة الخالية على القرص أقل من 200 م.ب",
          body: "أخلِ بعض المساحة قبل تثبيت الوكيل.",
        },
        already_installed: {
          title: "يوجد وكيل مثبّت بالفعل",
          body: "سيُحدَّث وتبقى جلساتك.",
        },
        no_restart_after_reboot: {
          title: "لن يعود الوكيل إلى العمل تلقائيًا بعد إعادة التشغيل",
          body: "سينبهك Merja إذا أُعيد تشغيل الخادم.",
        },
        tmux_missing: {
          title: "محرك الطرفيات غير موجود",
          body: "لن يمكن فتح الجلسات.",
        },
      } as Record<string, { title: string; body: string }>,
    },

    secure: {
      title: "احمِ خادمك",
      intro: "أربعة إعدادات لصد البرامج الآلية التي تطرق كل خادم.",
      later: "لاحقًا",
    },

    tools: {
      title: "جهّز أدوات الذكاء الاصطناعي",
      intro: "تعمل على الخادم، باشتراكاتك أنت.",
      skip: "تخطي هذه الخطوة",
    },

    verify: {
      title: "تحقق من أن لا شيء يضيع",
      intro:
        "يفتح Merja طرفية حقيقية، ويقطع اتصالها وهي تعمل، ثم يقارن الأسطر سطرًا سطرًا بعد الاستئناف.",
      steps: {
        open: "فتح طرفية على الخادم",
        write: "تشغيل برنامج يكتب باستمرار",
        cut: "قطع الاتصال أثناء عمله",
        resume: "الاستئناف دون فقدان أي سطر",
      },
      submit: "بدء الفحص",
      done: "خادمك جاهز",
      doneBody: `استمرت الجلسة دون ${here}، ثم استؤنفت من السطر نفسه تمامًا.`,
      phone:
        "هل لديك تطبيق Merja على iPhone؟ افتحه وTailscale متصل بالحساب نفسه، وسيقترح عليك هذا الخادم من تلقاء نفسه.",
      finish: "فتح Merja",
    },
  },

  forget: {
    abandon: "إلغاء الإعداد",
    abandonTitle: "هل تريد إلغاء الإعداد؟",
    remove: "إزالة هذا الخادم",
    removeTitle: (name: string) => `هل تريد إزالة ${isolate(name)}؟`,
    body: "يوقف Merja وكيله والجلسات المفتوحة، ثم يمحو من الخادم الوكيل ومفتاح SSH الخاص به. تبقى مشاريعك وClaude Code وCodex في مكانها.",
    confirm: "إزالة كل شيء من الخادم",
    onlyHere: `نسيانه على ${here} فقط`,
    onlyHereBody: `الخادم لا يستجيب؟ يمكنك نسيانه على ${here}. سيبقى الوكيل والمفتاح على الخادم.`,
  },

  needs: {
    title: "بقي أمر واحد يجب تنفيذه على الخادم",
    titleByHand: "ينقص الخادم برنامج",
    why: {
      linger: "دونه، يوقف الخادم جلساتك عند تسجيل خروجك.",
      git: "Git، اللازم لتتبع مشاريعك، غير موجود.",
      curl: "curl، اللازم لتثبيت Claude Code وCodex، غير موجود.",
    },
    ask: "يتطلب صلاحيات المسؤول، ويبدو أن حسابك لا يملكها.",
    run: "فتح طرفية",
    terminal: "تجهيز الخادم",
    help: "اكتب كلمة مرور الخادم ثم اضغط Enter. لا يظهر شيء أثناء الكتابة، ولا يحفظ Merja كلمة المرور.",
    done: "اكتملت متطلبات الخادم",
  },

  tools: {
    missing: "غير مثبّت",
    version: (version: string) => `الإصدار ${isolate(version)}`,
    versionUnknown: "مثبّت، الإصدار غير معروف",
    newer: (current: string, latest: string) => `${isolate(current)}، يتوفر ${isolate(latest)}`,
    install: (name: string) => `تثبيت ${isolate(name)}`,
    update: "تحديث",
    updateTitle: (name: string) => `تحديث ${isolate(name)}`,
    inUse: (names: string[]) =>
      names.length === 1
        ? `تستخدمها الجلسة “${isolate(names[0]!)}”.`
        : `تستخدمها ${plural(names.length, ["جلسة واحدة", "جلستان", "جلسات", "جلسة", "جلسة"])}: ${names.map((name) => `“${isolate(name)}”`).join("، ")}.`,
    reopens: (count: number) =>
      count > 1
        ? "بعد ذلك يعيد Merja فتح كل جلسة عند النقطة نفسها من محادثتها. وأي رد قيد الكتابة سينقطع."
        : "بعد ذلك يعيد Merja فتح الجلسة عند النقطة نفسها من المحادثة. وأي رد قيد الكتابة سينقطع.",
    reopensTool: "بعد ذلك يعيد Merja تشغيل الأداة. وأي رد قيد الكتابة سينقطع.",
    closeAndUpdate: (count: number) =>
      count > 1 ? "إغلاق الجلسات والتحديث" : "إغلاق الجلسة والتحديث",
    auto: "تحديث أدواتي تلقائيًا",
    autoBody: `يتولى الخادم ذلك، حتى و${here} ${away}. وينتظر دائمًا حتى لا تبقى أي جلسة تستخدم الأداة.`,
    expires: (days: number) =>
      days === 0
        ? "تنتهي الصلاحية اليوم"
        : `تنتهي الصلاحية بعد ${days === 1 ? "يوم واحد" : plural(days, ["يوم واحد", "يومين", "أيام", "يومًا", "يوم"])}`,
    running: "الأمر قيد التنفيذ:",
    jobFailed: (name: string) => `فشلت العملية على ${isolate(name)}`,
    jobFix: "اقرأ الأسطر الأخيرة أدناه وأصلح السبب، ثم أعد المحاولة.",
    connected: "مسجّل الدخول",
    login: {
      logged_in: "مسجّل الدخول",
      logged_out: "غير مسجّل الدخول",
      unknown: "الحالة غير معروفة",
    },
    signIn: "تسجيل الدخول",
    signInAgain: "تسجيل الدخول من جديد",
    addAccount: "إضافة حساب",
    addTitle: (name: string) => `إضافة حساب ${isolate(name)}`,
    accountName: "اسم الحساب",
    accountExample: "العمل",
    accountHint: "لتمييزه في Merja. يحتفظ كل حساب بإعداداته الخاصة.",
    accountMissing: "أدخل اسمًا، مثل “العمل”",
    accountActions: (label: string) => `إجراءات الحساب ${isolate(label)}`,
    removeAccount: "إزالة الحساب من Merja",
    rename: "إعادة التسمية",
    renameTitle: "إعادة تسمية الحساب",
    found: (folder: string) => `عُثر عليه في ${isolate(folder)}`,
    addFound: "إضافة",
    adopt: (label: string) => `إضافة الحساب ${isolate(label)}`,
    loginTitle: (label: string) => `تسجيل الدخول إلى الحساب ${isolate(label)}`,
    loginHelp: `اتبع التعليمات في الطرفية. تُفتح الروابط على ${here}.`,
    loginDone: "تم تسجيل الدخول إلى الحساب",
  },

  terminal: {
    reconnecting: "جارٍ إعادة الاتصال. جلستك مستمرة.",
    interrupted: "توقفت الجلسة بسبب إعادة تشغيل الخادم",
    ended: "انتهت الجلسة",
    reopen: "إعادة فتح الجلسة",
    find: "البحث في الجلسة",
    findPrevious: "النتيجة السابقة",
    findNext: "النتيجة التالية",
  },

  shell,
  chat,
  usage,
  config,
  effort,
  assistants,
  library,
  news,
  security,
  pulls,
  review,
  services,
  voice,
  weight,
  panel,
  points,
  search,
  issues,
};
