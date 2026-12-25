from pathlib import Path
import json

ROOT = Path(__file__).resolve().parents[1]


def dump(path, v):
    p = ROOT / path
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(v, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


en = {
    'brand': 'HUMAN-CENTRIC COMPUTING',
    'worldMap': 'Explore the field model',
    'demos': 'Technical demonstrations',
    'about': 'About this field study',
    'eyebrow': 'NATURE · KNOWLEDGE · HUMAN LIFE',
    'headline': 'Human-centric computing.\nFor real places and people.',
    'intro': 'Explore an interactive catchment study. Discover how a computing ecosystem can serve real people, communities, and the living world outside the screen.',
    'enter': 'Begin exploring',
    'read': 'Choose a reading path',
    'inspect': 'Investigate this place',
    'lens': 'See the relationships',
    'natural': 'Natural world',
    'information': 'Information geometry',
    'knowledge': 'Knowledge geometry',
    'socioeconomic': 'Socioeconomic geometry',
    'allRelations': 'All relationships',
    'hint': 'Drag to look · Scroll to move closer · Choose a place to travel',
    'pause': 'Pause motion',
    'resume': 'Resume motion',
    'support': 'Your path & support',
    'loading': 'Loading spatial field model…',
    'close': 'Close',
    'river': 'The river study',
    'canopy': 'The forest canopy',
    'commons': 'The commons',
    'atelier': 'The atelier',
    'observatory': 'The field station',
    'biology': 'Biological systems',
    'riverShort': 'Water, landscape and the information that helps us understand a place.',
    'canopyShort': 'Life is relationship. Explore nature, knowledge and shared understanding.',
    'commonsShort': 'People, purposes, responsibilities and practical support.',
    'atelierShort': 'Creative expression, sound and the origins of a work.',
    'observatoryShort': 'Light, measurement, computation and evidence.',
    'biologyShort': 'Biology across scales, with sources and uncertainty intact.',
    'run': 'Run through Synth',
    'running': 'Producing with the local platform…',
    'source': 'Inspect source & execution evidence',
    'live': 'Live native execution',
    'references': 'Explore existing technical demonstrations',
    'height': 'Terrain brush strength',
    'wavelength': 'Wavelength (nm)',
    'frequency': 'Frequency (Hz)',
    'purpose': 'What would you like to do?',
    'learn': 'Learn and explore',
    'research': 'Investigate the evidence',
    'create': 'Create a work',
    'participate': 'Participate and cooperate',
    'applyPath': 'Find my path',
    'largeText': 'Larger text',
    'reduceMotion': 'Reduce motion',
    'readingMode': 'Quiet reading background',
    'language': 'Language',
    'localeCode': 'Another language or locale (BCP 47)',
    'applyLanguage': 'Apply language',
    'fallback': 'Untranslated passages are shown in English and marked with their language. Translation packs can be added without changing the underlying model.',
    'languageNote': 'These are review translations. Language coverage and cultural suitability require native-language review.',
    'rightsAction': 'A synthetic community request',
    'summary': 'Read a community summary',
    'individual': 'Request individual records',
    'evaluate': 'Evaluate the request',
    'permitted': 'Permitted: synthetic summary returned',
    'refused': 'Refused: individual records were not returned',
    'rightsLimit': 'A real QualiaDB evaluation of authored synthetic norms. This demonstrates a bounded mechanism, not universal rights compliance.',
    'noResults': 'No matching source pages.',
    'findDemo': 'Find a capability, page or demonstration',
    'mapIntro': 'One connected catchment study. Many ways to understand, create and participate.',
    'pathStatus': 'Your chosen purpose changes the sequence. It does not grant access to private information.',
    'package': 'Download HMC package',
    'receipt': 'Production receipt',
    'reset': 'Return to overview',
    'native': 'Inspect native .10d in QualiaPortal',
    'inventory': 'Complete page & demo inventory',
    'opening': 'Loading…',
    'error': 'The operation could not complete. Its error is shown below.',
    'runtime': 'Current Synth catalog: {count} operations',
    'graphResult': 'Graph matches: {count}',
    'aboutTitle': 'An authored field model.\nAn ecosystem to understand.',
    'aboutCopy': 'This catchment study is an authored spatial model rendered natively by QualiaPortal via Rust/WASM over Q42 and VibeScript. The terrain and structures are imported and sealed as native .10d and .hmc assets through Synth.',
    'aboutGraph': 'The public website graph is published as a genuine .q42 volume and verified by the native QualiaDB reader. Declared-purpose anchors and typed relationships select the route; Vibe packages the resulting sequence. Authentication, private graph views, delegation and contestability remain separate host integration work.',
    'aboutLimits': 'The landscape and helix are artistic explanatory representations, not ecological or medical measurements. The existing demo index preserves all 202 source routes; those pages have individual qualification requirements.',
    'supportIntro': 'Choose the purpose and support that fit this visit. Preferences stay in this browser. Explore the same entities through a different sequence or presentation.',
    'riverBody': 'A river connects geology, soil, plants and human life. Information becomes useful when it remains connected to a place, a question and the conditions under which it was gathered. Change the bounded terrain brush below to run a real production operation and inspect its output.',
    'canopyBody': 'A tree is part of biological, ecological, cultural and informational relationships. Switch the relationship lens to see how these connections cross the landscape. The scene is an authored model; the linked biology, geometry and knowledge demonstrations expose their own inputs and scope.',
    'commonsBody': 'Sharing knowledge should support people and their purposes. Try a synthetic community request below. The actual QualiaDB deontic evaluator processes the authored norms, and the local host returns the summary only when the selected norm permits it. Individual records are never included in the response.',
    'atelierBody': 'A sound, a model or a written work carries human intention. Synth connects a production recipe to its output, so a creator can inspect, repeat and share the work. Generate a tone, listen deliberately, then inspect the source and package.',
    'observatoryBody': 'How can we inspect information about the physical world? Change the amplitude of a synthetic emitter, compile an electromagnetic field, and inspect its magnitude preview. The current preview is greyscale. This is a model estimate, not a sensor measurement or a complete Maxwell solver.',
    'biologyBody': 'Understanding a living body requires relationships across scale, purpose, evidence and uncertainty. The garden helix is a spatial invitation into the existing anatomy and biological demonstrations, not a biological dataset in itself.',
    'fieldStrength': 'Electric field amplitude (V/m)',
    'field-studio': 'The field studio',
    'field-studioShort': 'Living, working and making from a campsite.',
    'field-studioBody': 'A gold 2013 Volkswagen Passat wagon, a 1980 Jayco wind-up camper, solar panels on the ground and a Starlink Mini on the roof. This campsite reflects the circumstances in which this ecosystem has been developed: living, working, making and staying connected. The vehicle and camper are authored interpretations of the described models.',
}
dump('site/locales/en.json', en)
dump('site/locales/en-AU.json', en)

translations = {
    'ar': {'brand': 'حوسبة محورها الإنسان', 'worldMap': 'استكشف النموذج المكاني', 'demos': 'العروض التقنية', 'about': 'عن هذه الدراسة الميدانية', 'eyebrow': 'الطبيعة · المعرفة · حياة الإنسان', 'headline': 'حوسبة محورها الإنسان.\nلأماكن حقيقية وأناس حقيقيين.', 'intro': 'استكشف دراسة ميدانية تفاعلية لحوض النهر. اكتشف كيف يمكن لمنظومة حوسبة أن تخدم الناس والمجتمعات والعالم الطبيعي خارج الشاشة.', 'enter': 'ابدأ الاستكشاف', 'read': 'اختر مسار القراءة', 'inspect': 'استكشف هذا المكان', 'lens': 'شاهد العلاقات', 'natural': 'العالم الطبيعي', 'information': 'هندسة المعلومات', 'knowledge': 'هندسة المعرفة', 'socioeconomic': 'الهندسة الاجتماعية والاقتصادية', 'allRelations': 'جميع العلاقات', 'pause': 'إيقاف الحركة', 'resume': 'استئناف الحركة', 'support': 'مسارك واحتياجات الدعم', 'loading': 'جارٍ تحميل النموذج المكاني…', 'close': 'إغلاق', 'river': 'دراسة النهر', 'canopy': 'مظلة الغابة', 'commons': 'المجال المشترك', 'atelier': 'المشغل', 'observatory': 'المحطة الميدانية', 'biology': 'الأنظمة الحيوية', 'run': 'تنفيذ باستخدام Synth', 'running': 'جارٍ الإنتاج باستخدام المنصة المحلية…', 'purpose': 'ماذا تود أن تفعل؟', 'learn': 'التعلّم والاستكشاف', 'research': 'فحص الأدلة', 'create': 'إنشاء عمل', 'participate': 'المشاركة والتعاون', 'applyPath': 'اعثر على مساري', 'largeText': 'نص أكبر', 'reduceMotion': 'تقليل الحركة', 'readingMode': 'خلفية قراءة هادئة', 'language': 'اللغة', 'applyLanguage': 'تطبيق اللغة', 'summary': 'قراءة ملخص المجتمع', 'individual': 'طلب سجلات فردية', 'evaluate': 'تقييم الطلب', 'permitted': 'مسموح: تم إرجاع الملخص التجريبي', 'refused': 'مرفوض: لم تُرجَع السجلات الفردية', 'reset': 'العودة إلى النظرة العامة', 'inventory': 'فهرس الصفحات والعروض الكامل', 'runtime': 'كتالوج Synth الحالي: {count} عملية', 'graphResult': 'نتائج الرسم البياني: {count}'},
    'zh': {'brand': '以人为本的计算', 'worldMap': '探索空间模型', 'demos': '技术演示', 'about': '关于此实地研究', 'eyebrow': '自然 · 知识 · 人类生活', 'headline': '以人为本的计算。\n服务真实的地方与人。', 'intro': '探索交互式流域实地模型。了解计算生态如何服务于真实的人、社区以及屏幕之外的自然世界。', 'enter': '开始探索', 'read': '选择阅读路径', 'inspect': '探索此处', 'lens': '查看关系', 'natural': '自然世界', 'information': '信息几何', 'knowledge': '知识几何', 'socioeconomic': '社会经济几何', 'allRelations': '所有关系', 'pause': '暂停动态', 'resume': '恢复动态', 'support': '你的路径与支持', 'loading': '正在加载空间模型…', 'close': '关闭', 'river': '河流研究', 'canopy': '森林冠层', 'commons': '共享空间', 'atelier': '创作工坊', 'observatory': '野外观测站', 'biology': '生物系统', 'run': '通过 Synth 运行', 'running': '正在使用本地平台生成…', 'purpose': '你想做什么？', 'learn': '学习与探索', 'research': '研究证据', 'create': '创作作品', 'participate': '参与与合作', 'applyPath': '选择我的路径', 'largeText': '放大文字', 'reduceMotion': '减少动态', 'readingMode': '安静阅读背景', 'language': '语言', 'applyLanguage': '应用语言', 'summary': '阅读社区摘要', 'individual': '请求个人记录', 'evaluate': '评估请求', 'permitted': '已允许：已返回模拟摘要', 'refused': '已拒绝：未返回个人记录', 'reset': '返回全景', 'inventory': '完整页面与演示目录'},
    'es': {'brand': 'COMPUTACIÓN CENTRADA EN LAS PERSONAS', 'worldMap': 'Explorar el modelo espacial', 'demos': 'Demostraciones técnicas', 'about': 'Sobre este estudio de campo', 'eyebrow': 'NATURALEZA · CONOCIMIENTO · VIDA HUMANA', 'headline': 'Computación centrada en las personas.\nPara lugares y personas reales.', 'intro': 'Explora un estudio interactivo de cuenca. Descubre cómo un ecosistema informático puede servir a las personas, a las comunidades y al mundo vivo fuera de la pantalla.', 'enter': 'Empieza a explorar', 'read': 'Elige una ruta de lectura', 'inspect': 'Investiga este lugar', 'lens': 'Observa las relaciones', 'natural': 'Mundo natural', 'information': 'Geometría de la información', 'knowledge': 'Geometría del conocimiento', 'socioeconomic': 'Geometría socioeconómica', 'allRelations': 'Todas las relaciones', 'pause': 'Pausar movimiento', 'resume': 'Reanudar movimiento', 'support': 'Tu ruta y tus apoyos', 'loading': 'Cargando el modelo espacial…', 'close': 'Cerrar', 'river': 'Estudio del río', 'canopy': 'El dosel del bosque', 'commons': 'El espacio común', 'atelier': 'El taller', 'observatory': 'La estación de campo', 'biology': 'Sistemas biológicos', 'run': 'Ejecutar con Synth', 'running': 'Produciendo con la plataforma local…', 'purpose': '¿Qué te gustaría hacer?', 'learn': 'Aprender y explorar', 'research': 'Investigar la evidencia', 'create': 'Crear una obra', 'participate': 'Participar y cooperar', 'applyPath': 'Encontrar mi ruta', 'largeText': 'Texto más grande', 'reduceMotion': 'Reducir movimiento', 'readingMode': 'Fondo de lectura tranquilo', 'language': 'Idioma', 'applyLanguage': 'Aplicar idioma', 'summary': 'Leer un resumen comunitario', 'individual': 'Solicitar registros individuales', 'evaluate': 'Evaluar solicitud', 'reset': 'Volver a la vista general', 'inventory': 'Índice completo de páginas y demostraciones'},
    'fr': {'brand': 'INFORMATIQUE CENTRÉE SUR L’HUMAIN', 'worldMap': 'Explorer le modèle spatial', 'demos': 'Démonstrations techniques', 'about': 'À propos de cette étude', 'eyebrow': 'NATURE · CONNAISSANCE · VIE HUMAINE', 'headline': 'Informatique centrée sur l’humain.\nPour des lieux et des personnes réels.', 'intro': 'Explorez une étude interactive de bassin versant. Découvrez comment un écosystème informatique peut servir les personnes, les communautés et le monde vivant hors de l’écran.', 'enter': 'Commencer à explorer', 'read': 'Choisir un parcours de lecture', 'inspect': 'Explorer ce lieu', 'lens': 'Voir les relations', 'natural': 'Monde naturel', 'information': 'Géométrie de l’information', 'knowledge': 'Géométrie de la connaissance', 'socioeconomic': 'Géométrie socioéconomique', 'allRelations': 'Toutes les relations', 'pause': 'Suspendre le mouvement', 'resume': 'Reprendre le mouvement', 'support': 'Votre parcours et vos besoins', 'loading': 'Chargement du modèle spatial…', 'close': 'Fermer', 'river': 'Étude de la rivière', 'canopy': 'La canopée', 'commons': 'L’espace commun', 'atelier': 'L’atelier', 'observatory': 'La station de terrain', 'biology': 'Systèmes biologiques', 'run': 'Exécuter avec Synth', 'purpose': 'Que souhaitez-vous faire ?', 'learn': 'Apprendre et explorer', 'research': 'Examiner les preuves', 'create': 'Créer une œuvre', 'participate': 'Participer et coopérer', 'applyPath': 'Trouver mon parcours', 'largeText': 'Texte agrandi', 'reduceMotion': 'Réduire le mouvement', 'readingMode': 'Fond de lecture calme', 'language': 'Langue', 'applyLanguage': 'Appliquer la langue', 'summary': 'Lire un résumé communautaire', 'individual': 'Demander des dossiers individuels', 'evaluate': 'Évaluer la demande', 'reset': 'Revenir à la vue d’ensemble', 'inventory': 'Index des pages et démonstrations'},
    'hi': {'brand': 'मानव-केंद्रित कंप्यूटिंग', 'worldMap': 'स्थानिक मॉडल देखें', 'demos': 'तकनीकी प्रदर्शन', 'about': 'इस क्षेत्रीय अध्ययन के बारे में', 'eyebrow': 'प्रकृति · ज्ञान · मानव जीवन', 'headline': 'मानव-केंद्रित कंप्यूटिंग।\nवास्तविक स्थानों और लोगों के लिए।', 'intro': 'एक इंटरैक्टिव जलग्रहण अध्ययन का अन्वेषण करें। जानें कि कंप्यूटिंग का पारिस्थितिकी तंत्र वास्तविक लोगों, समुदायों और स्क्रीन के बाहर के प्राकृतिक संसार की सेवा कैसे कर सकता है।', 'enter': 'अन्वेषण शुरू करें', 'read': 'पढ़ने का मार्ग चुनें', 'inspect': 'इस स्थान को जानें', 'lens': 'संबंध देखें', 'natural': 'प्राकृतिक दुनिया', 'information': 'सूचना ज्यामिति', 'knowledge': 'ज्ञान ज्यामिति', 'socioeconomic': 'सामाजिक-आर्थिक ज्यामिति', 'allRelations': 'सभी संबंध', 'pause': 'गति रोकें', 'resume': 'गति फिर शुरू करें', 'support': 'आपका मार्ग और सहायता', 'loading': 'स्थानिक मॉडल लोड हो रहा है…', 'close': 'बंद करें', 'river': 'नदी अध्ययन', 'canopy': 'वन का वितान', 'commons': 'साझा स्थान', 'atelier': 'रचनाशाला', 'observatory': 'क्षेत्रीय केंद्र', 'biology': 'जैविक प्रणालियाँ', 'run': 'Synth के माध्यम से चलाएँ', 'purpose': 'आप क्या करना चाहेंगे?', 'learn': 'सीखें और अन्वेषण करें', 'research': 'साक्ष्यों की जाँच करें', 'create': 'रचना करें', 'participate': 'भाग लें और सहयोग करें', 'applyPath': 'मेरा मार्ग खोजें', 'largeText': 'बड़ा पाठ', 'reduceMotion': 'गति कम करें', 'readingMode': 'शांत पठन पृष्ठभूमि', 'language': 'भाषा', 'applyLanguage': 'भाषा लागू करें', 'summary': 'सामुदायिक सारांश पढ़ें', 'individual': 'व्यक्तिगत अभिलेख माँगें', 'evaluate': 'अनुरोध का मूल्यांकन करें', 'reset': 'समग्र दृश्य पर लौटें', 'inventory': 'सभी पृष्ठों और प्रदर्शनों की सूची'},
}
for lang, pack in translations.items():
    dump('site/locales/' + lang + '.json', pack)

exhibits = [
    {'id': 'river', 'position': [0, 2, 16], 'camera': [12, 8, 14], 'kind': 'terrain', 'modules': ['QualiaDB', 'Hypermedia', 'Synth'], 'links': ['domains-solvers.html', 'playground/living-world-showcase.html']},
    {'id': 'canopy', 'position': [-20, 6, -16], 'camera': [10, 8, 12], 'kind': 'relationships', 'modules': ['Ecopunk', 'QualiaDB', 'Hypermedia'], 'links': ['playground/living-world-showcase.html', 'graph.html']},
    {'id': 'commons', 'position': [-17, 5, 6], 'camera': [9, 6, 9], 'kind': 'rights', 'modules': ['Webizen', 'QualiaDB', 'Web Civics', 'Webizen Host'], 'links': ['agreement-instruments.html', 'agreement-ledger.html']},
    {'id': 'atelier', 'position': [20, 4, -7], 'camera': [10, 5, 11], 'kind': 'sound', 'modules': ['Synth', 'Poet', 'VibeScript', 'Hypermedia'], 'links': ['hypermedia-studio.html', 'audio-showcase.html']},
    {'id': 'observatory', 'position': [-15, 7, -32], 'camera': [11, 7, 13], 'kind': 'light', 'modules': ['Etalon', 'QualiaDB', 'Anvil', 'Synth'], 'links': ['emf-qac-showcase.html', 'vision-showcase.html', 'benchmark.html']},
    {'id': 'biology', 'position': [17, 6, -37], 'camera': [9, 5, 10], 'kind': 'biology', 'modules': ['Anatomy', 'QualiaDB', 'Hypermedia', 'Etalon'], 'links': ['playground/anatomy.html', 'playground/living-world-showcase.html']},
    {'id': 'field-studio', 'position': [-22, 2, 28], 'camera': [11, 3.3, 15], 'kind': 'campsite', 'modules': ['Webizen', 'Synth', 'Hypermedia', 'VibeScript'], 'links': ['hypermedia-studio.html']},
]
relations = [
    {'from': 'river', 'to': 'canopy', 'kind': 'knowledge'},
    {'from': 'canopy', 'to': 'biology', 'kind': 'knowledge'},
    {'from': 'river', 'to': 'observatory', 'kind': 'information'},
    {'from': 'observatory', 'to': 'biology', 'kind': 'information'},
    {'from': 'commons', 'to': 'river', 'kind': 'socioeconomic'},
    {'from': 'commons', 'to': 'atelier', 'kind': 'socioeconomic'},
    {'from': 'atelier', 'to': 'canopy', 'kind': 'knowledge'},
    {'from': 'commons', 'to': 'observatory', 'kind': 'information'},
    {'from': 'field-studio', 'to': 'atelier', 'kind': 'knowledge'},
    {'from': 'field-studio', 'to': 'commons', 'kind': 'socioeconomic'},
    {'from': 'river', 'to': 'field-studio', 'kind': 'information'},
]
manifest = {
    'version': 1,
    'id': 'catchment-field-study-v2',
    'environment': 'catchment-field-study',
    'exhibits': exhibits,
    'relationships': relations,
    'rendering': 'QualiaPortal native WebGPU via Rust/WASM; actual Q42 and VibeScript; generated browser loader only. Preserved legacy laboratory instruments are awaiting native UI migration.',
    'locale_policy': 'BCP 47; per-message language fallback; no canvas text for essential content',
}
dump('data/world.json', manifest)
lines = ['@prefix w: <https://webizen.au/world/> .', '@prefix r: <https://webizen.au/relation/> .']
for e in exhibits:
    lines.append(f'w:{e["id"]} r:kind w:{e["kind"]} .')
for e in relations:
    lines.append(f'w:{e["from"]} r:{e["kind"]} w:{e["to"]} .')
(ROOT / 'data/world.ttl').write_text('\n'.join(lines) + '\n', encoding='utf-8')
dump(
    'site/locales/coverage.json',
    {
        'source': 'en-AU',
        'messages': len(en),
        'packs': {
            k: {'translated': len(v), 'total': len(en), 'review': 'draft; native-language review required'}
            for k, v in translations.items()
        },
        'other_languages': 'Any canonical Unicode locale is accepted; unavailable messages use tagged English fallback.',
    },
)
# A JavaScript-free reading route preserves access without a 3D engine.
items = ''.join(
    '<section id="' + e['id'] + '"><h2>' + en[e['id']] + '</h2><p>' + en[e['id'] + 'Body'] + '</p><p>' + ', '.join(e['modules']) + '</p></section>'
    for e in exhibits
)
(ROOT / 'site/reading.html').write_text(
    '<!doctype html><html lang="en-AU"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>Webizen — Field study reading route</title><style>body{max-width:760px;margin:40px auto;padding:24px;background:#f3f0e4;color:#23402f;font:18px/1.7 system-ui}a{color:#286e4a}h1,h2{font-family:Georgia}section{margin:50px 0}</style><a href="/">Return to spatial field view</a><h1>Places, knowledge and human life.</h1><p>Human-centric computing ecosystem · Accessible English reading route. The interactive spatial view provides language packs and explicit fallback.</p>'
    + items
    + '<a href="/inventory.html">Complete source-page and demonstration inventory</a></html>\n',
    encoding='utf-8',
)
print('Built', len(exhibits), 'exhibits and', len(translations) + 2, 'language packs')
