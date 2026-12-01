#!/usr/bin/env bash
set -euo pipefail
IOS="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
OUT="${1:-$IOS/Generated/Localizations}"
TARGET="${2:-all}"

if [ "$TARGET" != widget ]; then
  mkdir -p "$OUT/App/ar.lproj" "$OUT/Settings.bundle/ar.lproj"
  cp "$IOS/Settings.bundle/Root.plist" "$OUT/Settings.bundle/Root.plist"

  cat >"$OUT/App/ar.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "يمكنك إنشاء لوحة ألوان من صورة تلتقطها.";
"ProCraft artwork" = "عمل فني بتنسيق ProCraft";
"ProCraft plugin" = "إضافة ProCraft";
"Artwork, brushes and palettes" = "أعمال فنية وفرش ولوحات ألوان";
"Pictures" = "صور";
"3D models" = "نماذج ثلاثية الأبعاد";
"Layered artwork" = "عمل فني متعدد الطبقات";
"Brushes" = "فرش";
"Palette" = "لوحة ألوان";
STRINGS

  cat >"$OUT/Settings.bundle/ar.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "تسهيلات الاستخدام";
"Canvas Orientation Memory" = "تذكر اتجاه مساحة الرسم";
"Color Description Notifications" = "إشعارات وصف الألوان";
"Disable Time-lapse" = "إيقاف التسجيل الزمني";
"Drag and Drop export" = "التصدير بالسحب والإفلات";
"Feedback Sounds" = "أصوات التفاعل";
"Fit Canvas Inside Interface" = "ملاءمة مساحة الرسم داخل الواجهة";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "مسافة بلوغ السرعة القصوى";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "تنسيق الملف المفضل";
"Preferred image format" = "تنسيق الصورة المفضل";
"ProCraft" = "ProCraft";
"Simplified Undos" = "تراجع مبسط";
"Single Touch Gestures Companion" = "مساعد إيماءات اللمس بإصبع واحد";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "مساعدة النقر - اعتماد موضع اللمسة الأولى";
STRINGS

  mkdir -p "$OUT/App/bn.lproj" "$OUT/Settings.bundle/bn.lproj"
  cat >"$OUT/App/bn.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "আপনার তোলা ছবির রং দিয়ে প্যালেট তৈরি করা যায়।";
"ProCraft artwork" = "ProCraft শিল্পকর্ম";
"ProCraft plugin" = "ProCraft প্লাগইন";
"Artwork, brushes and palettes" = "শিল্পকর্ম, ব্রাশ ও প্যালেট";
"Pictures" = "ছবি";
"3D models" = "৩ডি মডেল";
"Layered artwork" = "স্তরসহ শিল্পকর্ম";
"Brushes" = "ব্রাশ";
"Palette" = "প্যালেট";
STRINGS

  cat >"$OUT/Settings.bundle/bn.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "প্রবেশগম্যতা";
"Canvas Orientation Memory" = "ক্যানভাসের দিক মনে রাখুন";
"Color Description Notifications" = "রঙের নাম জানানো";
"Disable Time-lapse" = "টাইমল্যাপ্স বন্ধ রাখুন";
"Drag and Drop export" = "টেনে ছেড়ে রপ্তানি";
"Feedback Sounds" = "কাজের সাড়া হিসেবে শব্দ";
"Fit Canvas Inside Interface" = "ইন্টারফেসের ফাঁকে ক্যানভাস মেলান";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "সর্বোচ্চ গতি ধরার দূরত্ব";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "পছন্দের ফাইল ফরম্যাট";
"Preferred image format" = "পছন্দের ছবির ফরম্যাট";
"ProCraft" = "ProCraft";
"Simplified Undos" = "এক ধাপে পূর্বাবস্থায় ফেরা";
"Single Touch Gestures Companion" = "এক আঙুলের ইশারা সহায়ক";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "ট্যাপ সহায়তা - প্রথম স্পর্শের অবস্থান ধরুন";
STRINGS

  mkdir -p "$OUT/App/de.lproj" "$OUT/Settings.bundle/de.lproj"
  cat >"$OUT/App/de.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Mit der Kamera kannst du ein Foto aufnehmen und aus dessen Farben eine Palette erstellen.";
"ProCraft artwork" = "ProCraft-Bild";
"ProCraft plugin" = "ProCraft-Plugin";
"Artwork, brushes and palettes" = "Bilder, Pinsel und Paletten";
"Pictures" = "Bilder";
"3D models" = "3D-Modelle";
"Layered artwork" = "Bild mit Ebenen";
"Brushes" = "Pinsel";
"Palette" = "Palette";
STRINGS

  cat >"$OUT/Settings.bundle/de.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Bedienungshilfen";
"Canvas Orientation Memory" = "Ausrichtung der Leinwand merken";
"Color Description Notifications" = "Hinweise mit Farbnamen";
"Disable Time-lapse" = "Zeitrafferaufnahme deaktivieren";
"Drag and Drop export" = "Exportieren durch Ziehen und Ablegen";
"Feedback Sounds" = "Bestätigungstöne";
"Fit Canvas Inside Interface" = "Leinwand an freien Bereich anpassen";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Strecke bis zur Höchstgeschwindigkeit";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Bevorzugtes Dateiformat";
"Preferred image format" = "Bevorzugtes Bildformat";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Vereinfachtes Rückgängigmachen";
"Single Touch Gestures Companion" = "Leiste für Ein-Finger-Gesten";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Tipphilfe - ersten Berührungspunkt verwenden";
STRINGS

  mkdir -p "$OUT/App/es.lproj" "$OUT/Settings.bundle/es.lproj"
  cat >"$OUT/App/es.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "La cámara permite tomar una foto y crear una paleta con sus colores.";
"ProCraft artwork" = "Obra de ProCraft";
"ProCraft plugin" = "Complemento de ProCraft";
"Artwork, brushes and palettes" = "Obras, pinceles y paletas";
"Pictures" = "Imágenes";
"3D models" = "Modelos 3D";
"Layered artwork" = "Obra con capas";
"Brushes" = "Pinceles";
"Palette" = "Paleta";
STRINGS

  cat >"$OUT/Settings.bundle/es.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Accesibilidad";
"Canvas Orientation Memory" = "Recordar la orientación del lienzo";
"Color Description Notifications" = "Avisos con el nombre del color";
"Disable Time-lapse" = "Desactivar la grabación a cámara rápida";
"Drag and Drop export" = "Exportar al arrastrar y soltar";
"Feedback Sounds" = "Sonidos de la interfaz";
"Fit Canvas Inside Interface" = "Encajar el lienzo entre las barras";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Distancia para alcanzar la velocidad máxima";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Formato de archivo preferido";
"Preferred image format" = "Formato de imagen preferido";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Deshacer simplificado";
"Single Touch Gestures Companion" = "Panel de gestos con un dedo";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Asistencia de toque - usar el punto inicial";
STRINGS

  mkdir -p "$OUT/App/fil.lproj" "$OUT/Settings.bundle/fil.lproj"
  cat >"$OUT/App/fil.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Gamitin ang camera para kumuha ng litrato at gumawa ng paleta mula sa mga kulay nito.";
"ProCraft artwork" = "Gawa sa ProCraft";
"ProCraft plugin" = "Plugin ng ProCraft";
"Artwork, brushes and palettes" = "Mga gawa, brush at paleta";
"Pictures" = "Mga larawan";
"3D models" = "Mga modelong 3D";
"Layered artwork" = "Gawang may mga layer";
"Brushes" = "Mga brush";
"Palette" = "Paleta";
STRINGS

  cat >"$OUT/Settings.bundle/fil.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Accessibility";
"Canvas Orientation Memory" = "Tandaan ang oryentasyon ng canvas";
"Color Description Notifications" = "Ipakita ang pangalan ng kulay";
"Disable Time-lapse" = "I-off ang pag-record ng time-lapse";
"Drag and Drop export" = "I-export sa pag-drag at pag-drop";
"Feedback Sounds" = "Mga tunog ng interface";
"Fit Canvas Inside Interface" = "Ipagkasya ang canvas sa pagitan ng mga bar";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Distansiya bago maabot ang pinakamabilis na galaw";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Gustong format ng file";
"Preferred image format" = "Gustong format ng larawan";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Pinagsamang undo";
"Single Touch Gestures Companion" = "Panel ng gesture gamit ang isang daliri";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Tulong sa pag-tap - gamitin ang unang punto";
STRINGS

  mkdir -p "$OUT/App/fr.lproj" "$OUT/Settings.bundle/fr.lproj"
  cat >"$OUT/App/fr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Créez une palette à partir des couleurs d'une photo prise avec l'appareil photo.";
"ProCraft artwork" = "Création ProCraft";
"ProCraft plugin" = "Extension ProCraft";
"Artwork, brushes and palettes" = "Créations, pinceaux et palettes";
"Pictures" = "Images";
"3D models" = "Modèles 3D";
"Layered artwork" = "Création avec calques";
"Brushes" = "Pinceaux";
"Palette" = "Palette";
STRINGS

  cat >"$OUT/Settings.bundle/fr.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Accessibilité";
"Canvas Orientation Memory" = "Mémoriser l'orientation de la toile";
"Color Description Notifications" = "Notifications de nom de couleur";
"Disable Time-lapse" = "Désactiver l'enregistrement en accéléré";
"Drag and Drop export" = "Exportation par glisser-déposer";
"Feedback Sounds" = "Sons de confirmation";
"Fit Canvas Inside Interface" = "Ajuster la toile à l'espace disponible";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Distance pour atteindre la vitesse maximale";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Format de fichier préféré";
"Preferred image format" = "Format d'image préféré";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Annulations simplifiées";
"Single Touch Gestures Companion" = "Assistant de gestes à un doigt";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Assistance au toucher - utiliser le point de contact initial";
STRINGS

  mkdir -p "$OUT/App/hi.lproj" "$OUT/Settings.bundle/hi.lproj"
  cat >"$OUT/App/hi.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "कैमरे से फ़ोटो लें और उसके रंगों से पैलेट बनाएँ।";
"ProCraft artwork" = "ProCraft कलाकृति";
"ProCraft plugin" = "ProCraft प्लगइन";
"Artwork, brushes and palettes" = "कलाकृतियाँ, ब्रश और पैलेट";
"Pictures" = "चित्र";
"3D models" = "3D मॉडल";
"Layered artwork" = "लेयर वाली कलाकृति";
"Brushes" = "ब्रश";
"Palette" = "पैलेट";
STRINGS

  cat >"$OUT/Settings.bundle/hi.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "सुलभता";
"Canvas Orientation Memory" = "कैनवास की दिशा याद रखें";
"Color Description Notifications" = "रंग के नाम की सूचना";
"Disable Time-lapse" = "टाइमलैप्स रिकॉर्डिंग बंद करें";
"Drag and Drop export" = "खींचकर छोड़ने से एक्सपोर्ट करें";
"Feedback Sounds" = "कार्रवाई की ध्वनियाँ";
"Fit Canvas Inside Interface" = "इंटरफ़ेस के खाली हिस्से में कैनवास फ़िट करें";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "अधिकतम गति तक पहुँचने की दूरी";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "पसंदीदा फ़ाइल फ़ॉर्मैट";
"Preferred image format" = "पसंदीदा चित्र फ़ॉर्मैट";
"ProCraft" = "ProCraft";
"Simplified Undos" = "आसान अनडू";
"Single Touch Gestures Companion" = "एक उंगली वाले जेस्चर की सहायक पट्टी";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "टैप सहायता - पहले स्पर्श की जगह इस्तेमाल करें";
STRINGS

  mkdir -p "$OUT/App/id.lproj" "$OUT/Settings.bundle/id.lproj"
  cat >"$OUT/App/id.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Gunakan kamera untuk mengambil foto dan membuat palet dari warnanya.";
"ProCraft artwork" = "Karya ProCraft";
"ProCraft plugin" = "Plugin ProCraft";
"Artwork, brushes and palettes" = "Karya, kuas, dan palet";
"Pictures" = "Gambar";
"3D models" = "Model 3D";
"Layered artwork" = "Karya berlapis";
"Brushes" = "Kuas";
"Palette" = "Palet";
STRINGS

  cat >"$OUT/Settings.bundle/id.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Aksesibilitas";
"Canvas Orientation Memory" = "Ingat orientasi kanvas";
"Color Description Notifications" = "Notifikasi nama warna";
"Disable Time-lapse" = "Nonaktifkan rekaman selang waktu";
"Drag and Drop export" = "Ekspor dengan seret dan lepas";
"Feedback Sounds" = "Bunyi konfirmasi";
"Fit Canvas Inside Interface" = "Sesuaikan kanvas dengan ruang antarmuka";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Jarak untuk mencapai kecepatan maksimum";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Format berkas pilihan";
"Preferred image format" = "Format gambar pilihan";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Urungkan sederhana";
"Single Touch Gestures Companion" = "Bilah gestur satu jari";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Bantuan ketuk - gunakan titik sentuh pertama";
STRINGS

  mkdir -p "$OUT/App/it.lproj" "$OUT/Settings.bundle/it.lproj"
  cat >"$OUT/App/it.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Usa la fotocamera per creare una palette dai colori di una foto.";
"ProCraft artwork" = "Opera ProCraft";
"ProCraft plugin" = "Plugin ProCraft";
"Artwork, brushes and palettes" = "Opere, pennelli e palette";
"Pictures" = "Immagini";
"3D models" = "Modelli 3D";
"Layered artwork" = "Opera con livelli";
"Brushes" = "Pennelli";
"Palette" = "Palette";
STRINGS

  cat >"$OUT/Settings.bundle/it.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Accessibilità";
"Canvas Orientation Memory" = "Ricorda l'orientamento della tela";
"Color Description Notifications" = "Notifiche con il nome del colore";
"Disable Time-lapse" = "Disattiva registrazione timelapse";
"Drag and Drop export" = "Esporta con trascinamento";
"Feedback Sounds" = "Suoni di conferma";
"Fit Canvas Inside Interface" = "Adatta la tela allo spazio disponibile";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Distanza per raggiungere la velocità massima";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Formato file preferito";
"Preferred image format" = "Formato immagine preferito";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Annullamento semplificato";
"Single Touch Gestures Companion" = "Barra dei gesti a un dito";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Assistente tocco - Usa il punto di contatto iniziale";
STRINGS

  mkdir -p "$OUT/App/ja.lproj" "$OUT/Settings.bundle/ja.lproj"
  cat >"$OUT/App/ja.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "カメラで撮影した写真の色からパレットを作成できます。";
"ProCraft artwork" = "ProCraftの作品";
"ProCraft plugin" = "ProCraftプラグイン";
"Artwork, brushes and palettes" = "作品、ブラシ、パレット";
"Pictures" = "画像";
"3D models" = "3Dモデル";
"Layered artwork" = "レイヤー付きの作品";
"Brushes" = "ブラシ";
"Palette" = "パレット";
STRINGS

  cat >"$OUT/Settings.bundle/ja.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "アクセシビリティ";
"Canvas Orientation Memory" = "キャンバスの向きを記憶";
"Color Description Notifications" = "色の名前を通知";
"Disable Time-lapse" = "タイムラプス録画を無効にする";
"Drag and Drop export" = "ドラッグアンドドロップで書き出す";
"Feedback Sounds" = "操作音";
"Fit Canvas Inside Interface" = "操作バーに重ならないようにキャンバスを表示";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "最高速度に達するまでの距離";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "優先ファイル形式";
"Preferred image format" = "優先画像形式";
"ProCraft" = "ProCraft";
"Simplified Undos" = "取り消し操作を簡略化";
"Single Touch Gestures Companion" = "1本指のジェスチャーバー";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "タップ補助 - 最初に触れた位置を使用";
STRINGS

  mkdir -p "$OUT/App/ko.lproj" "$OUT/Settings.bundle/ko.lproj"
  cat >"$OUT/App/ko.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "카메라로 촬영한 사진의 색으로 팔레트를 만들 수 있습니다.";
"ProCraft artwork" = "ProCraft 작품";
"ProCraft plugin" = "ProCraft 플러그인";
"Artwork, brushes and palettes" = "작품, 브러시 및 팔레트";
"Pictures" = "이미지";
"3D models" = "3D 모델";
"Layered artwork" = "레이어가 있는 작품";
"Brushes" = "브러시";
"Palette" = "팔레트";
STRINGS

  cat >"$OUT/Settings.bundle/ko.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "손쉬운 사용";
"Canvas Orientation Memory" = "캔버스 방향 기억";
"Color Description Notifications" = "색 이름 알림";
"Disable Time-lapse" = "타임랩스 기록 끄기";
"Drag and Drop export" = "드래그 앤 드롭으로 내보내기";
"Feedback Sounds" = "조작음";
"Fit Canvas Inside Interface" = "도구 막대와 겹치지 않게 캔버스 맞추기";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "최대 속도에 도달하는 거리";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "선호 파일 형식";
"Preferred image format" = "선호 이미지 형식";
"ProCraft" = "ProCraft";
"Simplified Undos" = "실행 취소 간소화";
"Single Touch Gestures Companion" = "한 손가락 제스처 막대";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "탭 지원 - 처음 닿은 위치 사용";
STRINGS

  mkdir -p "$OUT/App/mr.lproj" "$OUT/Settings.bundle/mr.lproj"
  cat >"$OUT/App/mr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "कॅमेऱ्याने फोटो घेऊन त्यातील रंगांचे पॅलेट तयार करता येते.";
"ProCraft artwork" = "ProCraft कलाकृती";
"ProCraft plugin" = "ProCraft प्लगइन";
"Artwork, brushes and palettes" = "कलाकृती, ब्रश आणि पॅलेट";
"Pictures" = "चित्रे";
"3D models" = "3D मॉडेल";
"Layered artwork" = "थर असलेली कलाकृती";
"Brushes" = "ब्रश";
"Palette" = "पॅलेट";
STRINGS

  cat >"$OUT/Settings.bundle/mr.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "सुलभता";
"Canvas Orientation Memory" = "कॅनव्हासची दिशा लक्षात ठेवा";
"Color Description Notifications" = "रंगाचे नाव दाखवा";
"Disable Time-lapse" = "टाइम-लॅप्स बंद करा";
"Drag and Drop export" = "ओढून सोडताना निर्यात";
"Feedback Sounds" = "कृतींचे आवाज";
"Fit Canvas Inside Interface" = "नियंत्रणपट्ट्यांच्या आत कॅनव्हास बसवा";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "कमाल गतीसाठी अंतर";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "पसंतीचा फाइल फॉरमॅट";
"Preferred image format" = "पसंतीचा चित्र फॉरमॅट";
"ProCraft" = "ProCraft";
"Simplified Undos" = "टप्पे एकत्र पूर्ववत करा";
"Single Touch Gestures Companion" = "एका बोटाच्या हावभावांची पट्टी";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "टॅप सहाय्य (पहिल्या स्पर्शाची जागा वापरा)";
STRINGS

  mkdir -p "$OUT/App/ms.lproj" "$OUT/Settings.bundle/ms.lproj"
  cat >"$OUT/App/ms.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Gunakan kamera untuk mengambil foto dan membuat palet daripada warnanya.";
"ProCraft artwork" = "Karya ProCraft";
"ProCraft plugin" = "Pemalam ProCraft";
"Artwork, brushes and palettes" = "Karya, berus dan palet";
"Pictures" = "Imej";
"3D models" = "Model 3D";
"Layered artwork" = "Karya berlapis";
"Brushes" = "Berus";
"Palette" = "Palet";
STRINGS

  cat >"$OUT/Settings.bundle/ms.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Kebolehcapaian";
"Canvas Orientation Memory" = "Ingat orientasi kanvas";
"Color Description Notifications" = "Pemberitahuan nama warna";
"Disable Time-lapse" = "Matikan rakaman selang masa";
"Drag and Drop export" = "Eksport secara seret dan lepas";
"Feedback Sounds" = "Bunyi maklum balas";
"Fit Canvas Inside Interface" = "Muatkan kanvas dalam ruang antara muka";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Jarak untuk mencapai kelajuan maksimum";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Format fail pilihan";
"Preferred image format" = "Format imej pilihan";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Buat asal ringkas";
"Single Touch Gestures Companion" = "Bar gerak isyarat satu jari";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Bantuan ketik - gunakan kedudukan sentuhan awal";
STRINGS

  mkdir -p "$OUT/App/pa-Guru.lproj" "$OUT/Settings.bundle/pa-Guru.lproj"
  cat >"$OUT/App/pa-Guru.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "ਕੈਮਰੇ ਨਾਲ ਫੋਟੋ ਖਿੱਚ ਕੇ ਉਸ ਦੇ ਰੰਗਾਂ ਦੀ ਪੈਲੇਟ ਬਣਾ ਸਕਦੇ ਹੋ।";
"ProCraft artwork" = "ProCraft ਰਚਨਾ";
"ProCraft plugin" = "ProCraft ਪਲੱਗਇਨ";
"Artwork, brushes and palettes" = "ਰਚਨਾਵਾਂ, ਬੁਰਸ਼ ਅਤੇ ਪੈਲੇਟ";
"Pictures" = "ਤਸਵੀਰਾਂ";
"3D models" = "3D ਮਾਡਲ";
"Layered artwork" = "ਪਰਤਾਂ ਵਾਲੀ ਰਚਨਾ";
"Brushes" = "ਬੁਰਸ਼";
"Palette" = "ਪੈਲੇਟ";
STRINGS

  cat >"$OUT/Settings.bundle/pa-Guru.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "ਪਹੁੰਚਯੋਗਤਾ";
"Canvas Orientation Memory" = "ਕੈਨਵਸ ਦਾ ਰੁਖ ਯਾਦ ਰੱਖੋ";
"Color Description Notifications" = "ਰੰਗ ਦੇ ਨਾਂ ਦੀਆਂ ਸੂਚਨਾਵਾਂ";
"Disable Time-lapse" = "ਟਾਈਮ-ਲੈਪਸ ਬੰਦ ਕਰੋ";
"Drag and Drop export" = "ਖਿੱਚ ਕੇ ਛੱਡਣ ਨਾਲ ਐਕਸਪੋਰਟ";
"Feedback Sounds" = "ਕਿਰਿਆਵਾਂ ਦੀਆਂ ਆਵਾਜ਼ਾਂ";
"Fit Canvas Inside Interface" = "ਕੈਨਵਸ ਇੰਟਰਫੇਸ ਦੇ ਅੰਦਰ ਫਿੱਟ ਕਰੋ";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "ਸਭ ਤੋਂ ਤੇਜ਼ ਚਾਲ ਦੀ ਦੂਰੀ";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "ਪਸੰਦੀਦਾ ਫ਼ਾਈਲ ਫਾਰਮੈਟ";
"Preferred image format" = "ਪਸੰਦੀਦਾ ਤਸਵੀਰ ਫਾਰਮੈਟ";
"ProCraft" = "ProCraft";
"Simplified Undos" = "ਸੌਖਾ ਵਾਪਸ ਕਰਨਾ";
"Single Touch Gestures Companion" = "ਇੱਕ ਉਂਗਲ ਦੇ ਇਸ਼ਾਰਿਆਂ ਦੀ ਸਹਾਇਕ ਪੱਟੀ";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "ਪਹਿਲੀ ਛੋਹ ਦੀ ਥਾਂ 'ਤੇ ਟੈਪ ਲਾਓ";
STRINGS

  mkdir -p "$OUT/App/pl.lproj" "$OUT/Settings.bundle/pl.lproj"
  cat >"$OUT/App/pl.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Za pomocą aparatu możesz zrobić zdjęcie i utworzyć paletę z jego kolorów.";
"ProCraft artwork" = "Praca ProCraft";
"ProCraft plugin" = "Wtyczka ProCraft";
"Artwork, brushes and palettes" = "Prace, pędzle i palety";
"Pictures" = "Obrazy";
"3D models" = "Modele 3D";
"Layered artwork" = "Praca z warstwami";
"Brushes" = "Pędzle";
"Palette" = "Paleta";
STRINGS

  cat >"$OUT/Settings.bundle/pl.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Dostępność";
"Canvas Orientation Memory" = "Zapamiętuj orientację płótna";
"Color Description Notifications" = "Powiadomienia z nazwą koloru";
"Disable Time-lapse" = "Wyłącz nagrywanie poklatkowe";
"Drag and Drop export" = "Eksport przez przeciąganie";
"Feedback Sounds" = "Dźwięki interfejsu";
"Fit Canvas Inside Interface" = "Dopasuj płótno do obszaru roboczego";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Odległość do maksymalnej prędkości";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Preferowany format pliku";
"Preferred image format" = "Preferowany format obrazu";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Uproszczone cofanie";
"Single Touch Gestures Companion" = "Panel gestów jednym palcem";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Asysta stuknięć - używaj początkowej pozycji dotyku";
STRINGS

  mkdir -p "$OUT/App/pt-BR.lproj" "$OUT/Settings.bundle/pt-BR.lproj"
  cat >"$OUT/App/pt-BR.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Você pode criar uma paleta com as cores de uma foto que tirar.";
"ProCraft artwork" = "Arte do ProCraft";
"ProCraft plugin" = "Plugin do ProCraft";
"Artwork, brushes and palettes" = "Artes, pincéis e paletas";
"Pictures" = "Imagens";
"3D models" = "Modelos 3D";
"Layered artwork" = "Arte com camadas";
"Brushes" = "Pincéis";
"Palette" = "Paleta";
STRINGS

  cat >"$OUT/Settings.bundle/pt-BR.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Acessibilidade";
"Canvas Orientation Memory" = "Lembrar a orientação da tela";
"Color Description Notifications" = "Avisos com o nome da cor";
"Disable Time-lapse" = "Desativar time-lapse";
"Drag and Drop export" = "Exportar ao arrastar e soltar";
"Feedback Sounds" = "Sons de interação";
"Fit Canvas Inside Interface" = "Ajustar a tela ao espaço da interface";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Distância para velocidade máxima";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Formato de arquivo preferido";
"Preferred image format" = "Formato de imagem preferido";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Desfazer simplificado";
"Single Touch Gestures Companion" = "Assistente de gestos com um dedo";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Assistência de toque pelo ponto de contato inicial";
STRINGS

  mkdir -p "$OUT/App/ru.lproj" "$OUT/Settings.bundle/ru.lproj"
  cat >"$OUT/App/ru.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Камера нужна, чтобы сделать фото и создать палитру из его цветов.";
"ProCraft artwork" = "Работа ProCraft";
"ProCraft plugin" = "Плагин ProCraft";
"Artwork, brushes and palettes" = "Работы, кисти и палитры";
"Pictures" = "Изображения";
"3D models" = "Модели 3D";
"Layered artwork" = "Работа со слоями";
"Brushes" = "Кисти";
"Palette" = "Палитра";
STRINGS

  cat >"$OUT/Settings.bundle/ru.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Универсальный доступ";
"Canvas Orientation Memory" = "Запоминать положение холста";
"Color Description Notifications" = "Показывать названия цветов";
"Disable Time-lapse" = "Отключить запись таймлапса";
"Drag and Drop export" = "Экспорт перетаскиванием";
"Feedback Sounds" = "Звуки интерфейса";
"Fit Canvas Inside Interface" = "Вписывать холст между панелями";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Расстояние до максимальной скорости";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Предпочитаемый формат файла";
"Preferred image format" = "Предпочитаемый формат изображения";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Упрощённая отмена";
"Single Touch Gestures Companion" = "Панель жестов одним пальцем";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Помощь при касании - учитывать начальную точку";
STRINGS

  mkdir -p "$OUT/App/sw.lproj" "$OUT/Settings.bundle/sw.lproj"
  cat >"$OUT/App/sw.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Unaweza kuunda paleti kwa kutumia rangi za picha unayopiga.";
"ProCraft artwork" = "Mchoro wa ProCraft";
"ProCraft plugin" = "Programu jalizi ya ProCraft";
"Artwork, brushes and palettes" = "Michoro, brashi na paleti";
"Pictures" = "Picha";
"3D models" = "Modeli za 3D";
"Layered artwork" = "Mchoro wenye matabaka";
"Brushes" = "Brashi";
"Palette" = "Paleti";
STRINGS

  cat >"$OUT/Settings.bundle/sw.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Ufikivu";
"Canvas Orientation Memory" = "Kumbuka mzunguko wa turubai";
"Color Description Notifications" = "Arifa za majina ya rangi";
"Disable Time-lapse" = "Zima kurekodi kwa mwendo wa kasi";
"Drag and Drop export" = "Hamisha kwa kuburuta na kudondosha";
"Feedback Sounds" = "Sauti za vitendo";
"Fit Canvas Inside Interface" = "Tosheleza turubai ndani ya kiolesura";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Umbali wa kufikia kasi ya juu";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Umbizo la faili linalopendelewa";
"Preferred image format" = "Umbizo la picha linalopendelewa";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Kutendua kwa njia rahisi";
"Single Touch Gestures Companion" = "Upau wa ishara za kidole kimoja";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Tumia mahali kidole kilipogusa kwanza";
STRINGS

  mkdir -p "$OUT/App/ta.lproj" "$OUT/Settings.bundle/ta.lproj"
  cat >"$OUT/App/ta.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "நீங்கள் எடுக்கும் ஒளிப்படத்தின் நிறங்களிலிருந்து நிறத்தட்டை உருவாக்கலாம்.";
"ProCraft artwork" = "ProCraft படைப்பு";
"ProCraft plugin" = "ProCraft செருகுநிரல்";
"Artwork, brushes and palettes" = "படைப்புகள், தூரிகைகள், நிறத்தட்டுகள்";
"Pictures" = "படங்கள்";
"3D models" = "3D மாதிரிகள்";
"Layered artwork" = "அடுக்குகளுள்ள படைப்பு";
"Brushes" = "தூரிகைகள்";
"Palette" = "நிறத்தட்டு";
STRINGS

  cat >"$OUT/Settings.bundle/ta.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "அணுகல்தன்மை";
"Canvas Orientation Memory" = "வரைதள நோக்குநிலையை நினைவில் வை";
"Color Description Notifications" = "நிறப் பெயர் அறிவிப்புகள்";
"Disable Time-lapse" = "காலச்சுருக்கப் பதிவை முடக்கு";
"Drag and Drop export" = "இழுத்து விட்டு ஏற்றுமதி";
"Feedback Sounds" = "செயல் ஒலிகள்";
"Fit Canvas Inside Interface" = "வரைதளத்தை இடைமுகத்துக்குள் பொருத்து";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "அதிகபட்ச வேகத் தொலைவு";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "விருப்பமான கோப்பு வடிவம்";
"Preferred image format" = "விருப்பமான பட வடிவம்";
"ProCraft" = "ProCraft";
"Simplified Undos" = "எளிய செயல்தவிர்ப்பு";
"Single Touch Gestures Companion" = "ஒரு விரல் சைகைகளுக்கான துணைப் பட்டை";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "முதலில் தொட்ட இடத்திலேயே பதிவுசெய்";
STRINGS

  mkdir -p "$OUT/App/te.lproj" "$OUT/Settings.bundle/te.lproj"
  cat >"$OUT/App/te.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "మీరు తీసిన ఫోటో రంగులతో ప్యాలెట్ తయారు చేయవచ్చు.";
"ProCraft artwork" = "ProCraft చిత్రం";
"ProCraft plugin" = "ProCraft ప్లగిన్";
"Artwork, brushes and palettes" = "చిత్రాలు, బ్రష్‌లు, ప్యాలెట్‌లు";
"Pictures" = "బొమ్మలు";
"3D models" = "3D నమూనాలు";
"Layered artwork" = "పొరలతో కూడిన చిత్రం";
"Brushes" = "బ్రష్‌లు";
"Palette" = "ప్యాలెట్";
STRINGS

  cat >"$OUT/Settings.bundle/te.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "అందుబాటు సౌలభ్యం";
"Canvas Orientation Memory" = "కాన్వాస్ దిశను గుర్తుంచుకో";
"Color Description Notifications" = "రంగు పేరు నోటిఫికేషన్‌లు";
"Disable Time-lapse" = "టైమ్ ల్యాప్స్‌ను ఆఫ్ చేయి";
"Drag and Drop export" = "లాగి వదిలి ఎగుమతి చేయి";
"Feedback Sounds" = "చర్యల శబ్దాలు";
"Fit Canvas Inside Interface" = "ఇంటర్‌ఫేస్ లోపల కాన్వాస్‌ను సరిపెట్టు";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "గరిష్ఠ వేగ దూరం";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "ఇష్టపడే ఫైల్ ఫార్మాట్";
"Preferred image format" = "ఇష్టపడే బొమ్మ ఫార్మాట్";
"ProCraft" = "ProCraft";
"Simplified Undos" = "సరళమైన రద్దు చర్యలు";
"Single Touch Gestures Companion" = "ఒక్క వేలు సంజ్ఞల సహాయ పట్టీ";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "ముందుగా తాకిన చోట ట్యాప్ నమోదు చేయి";
STRINGS

  mkdir -p "$OUT/App/th.lproj" "$OUT/Settings.bundle/th.lproj"
  cat >"$OUT/App/th.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "ใช้กล้องถ่ายรูปเพื่อสร้างจานสีจากสีในภาพ";
"ProCraft artwork" = "ผลงาน ProCraft";
"ProCraft plugin" = "ปลั๊กอิน ProCraft";
"Artwork, brushes and palettes" = "ผลงาน แปรง และจานสี";
"Pictures" = "ภาพ";
"3D models" = "โมเดล 3D";
"Layered artwork" = "ผลงานแบบมีเลเยอร์";
"Brushes" = "แปรง";
"Palette" = "จานสี";
STRINGS

  cat >"$OUT/Settings.bundle/th.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "การช่วยการเข้าถึง";
"Canvas Orientation Memory" = "จำมุมแคนวาส";
"Color Description Notifications" = "แจ้งชื่อสี";
"Disable Time-lapse" = "ปิดไทม์แลปส์";
"Drag and Drop export" = "ลากแล้ววางเพื่อส่งออก";
"Feedback Sounds" = "เสียงตอบสนอง";
"Fit Canvas Inside Interface" = "ปรับแคนวาสให้พอดีกับส่วนควบคุม";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "ระยะที่ถึงความเร็วสูงสุด";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "รูปแบบไฟล์ที่ต้องการ";
"Preferred image format" = "รูปแบบภาพที่ต้องการ";
"ProCraft" = "ProCraft";
"Simplified Undos" = "เลิกทำแบบย่อ";
"Single Touch Gestures Companion" = "แผงท่าทางสำหรับนิ้วเดียว";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "ตัวช่วยการแตะ - ใช้ตำแหน่งแรกที่สัมผัส";
STRINGS

  mkdir -p "$OUT/App/tr.lproj" "$OUT/Settings.bundle/tr.lproj"
  cat >"$OUT/App/tr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Çektiğiniz fotoğraftaki renklerden bir palet oluşturabilirsiniz.";
"ProCraft artwork" = "ProCraft çalışması";
"ProCraft plugin" = "ProCraft eklentisi";
"Artwork, brushes and palettes" = "Çalışmalar, fırçalar ve paletler";
"Pictures" = "Görseller";
"3D models" = "3B modeller";
"Layered artwork" = "Katmanlı çalışma";
"Brushes" = "Fırçalar";
"Palette" = "Palet";
STRINGS

  cat >"$OUT/Settings.bundle/tr.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Erişilebilirlik";
"Canvas Orientation Memory" = "Tuval yönünü hatırla";
"Color Description Notifications" = "Renk adı bildirimleri";
"Disable Time-lapse" = "Hızlandırılmış kaydı kapat";
"Drag and Drop export" = "Sürükle bırak ile dışa aktar";
"Feedback Sounds" = "Bildirim Sesleri";
"Fit Canvas Inside Interface" = "Tuvali arayüze sığdır";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "En yüksek hıza ulaşma mesafesi";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Tercih edilen dosya biçimi";
"Preferred image format" = "Tercih edilen görsel biçimi";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Basitleştirilmiş geri alma";
"Single Touch Gestures Companion" = "Tek parmak hareketleri paneli";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Dokunma Yardımı - İlk Dokunma Konumunu Kullan";
STRINGS

  mkdir -p "$OUT/App/uk.lproj" "$OUT/Settings.bundle/uk.lproj"
  cat >"$OUT/App/uk.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Кольори зі зробленого фото можна використати для створення палітри.";
"ProCraft artwork" = "Робота ProCraft";
"ProCraft plugin" = "Плагін ProCraft";
"Artwork, brushes and palettes" = "Роботи, пензлі й палітри";
"Pictures" = "Зображення";
"3D models" = "Моделі 3D";
"Layered artwork" = "Робота із шарами";
"Brushes" = "Пензлі";
"Palette" = "Палітра";
STRINGS

  cat >"$OUT/Settings.bundle/uk.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Доступність";
"Canvas Orientation Memory" = "Запам'ятовувати орієнтацію полотна";
"Color Description Notifications" = "Сповіщати назву кольору";
"Disable Time-lapse" = "Вимкнути запис малювання";
"Drag and Drop export" = "Експорт перетягуванням";
"Feedback Sounds" = "Звуки дій";
"Fit Canvas Inside Interface" = "Уміщувати полотно між панелями";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Відстань до максимальної швидкості";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Бажаний формат файлу";
"Preferred image format" = "Бажаний формат зображення";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Спрощені жести скасування";
"Single Touch Gestures Companion" = "Панель жестів одним пальцем";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Допомога з дотиком - початкова точка";
STRINGS

  mkdir -p "$OUT/App/ur.lproj" "$OUT/Settings.bundle/ur.lproj"
  cat >"$OUT/App/ur.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "آپ اپنی لی ہوئی تصویر کے رنگوں سے پیلیٹ بنا سکتے ہیں۔";
"ProCraft artwork" = "ProCraft کا فن پارہ";
"ProCraft plugin" = "ProCraft کا پلگ اِن";
"Artwork, brushes and palettes" = "فن پارے، برش اور پیلیٹ";
"Pictures" = "تصاویر";
"3D models" = "تین بعدی ماڈل";
"Layered artwork" = "تہوں والا فن پارہ";
"Brushes" = "برش";
"Palette" = "پیلیٹ";
STRINGS

  cat >"$OUT/Settings.bundle/ur.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "رسائی کی سہولتیں";
"Canvas Orientation Memory" = "کینوس کی سمت یاد رکھیں";
"Color Description Notifications" = "رنگ کے نام کی اطلاعات";
"Disable Time-lapse" = "ٹائم لیپس بند کریں";
"Drag and Drop export" = "کھینچ کر چھوڑنے سے برآمد";
"Feedback Sounds" = "ردعمل کی آوازیں";
"Fit Canvas Inside Interface" = "کینوس کو انٹرفیس میں فٹ کریں";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "زیادہ سے زیادہ رفتار کا فاصلہ";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "پسندیدہ فائل فارمیٹ";
"Preferred image format" = "پسندیدہ تصویری فارمیٹ";
"ProCraft" = "ProCraft";
"Simplified Undos" = "واپسی کے آسان اشارے";
"Single Touch Gestures Companion" = "ایک انگلی کے اشاروں کا پینل";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "لمس کی مدد - پہلا چھوا ہوا نقطہ استعمال کریں";
STRINGS

  mkdir -p "$OUT/App/vi.lproj" "$OUT/Settings.bundle/vi.lproj"
  cat >"$OUT/App/vi.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "Bạn có thể tạo bảng màu từ các màu trong ảnh vừa chụp.";
"ProCraft artwork" = "Tác phẩm ProCraft";
"ProCraft plugin" = "Tiện ích ProCraft";
"Artwork, brushes and palettes" = "Tác phẩm, cọ và bảng màu";
"Pictures" = "Ảnh";
"3D models" = "Mô hình 3D";
"Layered artwork" = "Tác phẩm có lớp";
"Brushes" = "Cọ";
"Palette" = "Bảng màu";
STRINGS

  cat >"$OUT/Settings.bundle/vi.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "Trợ năng";
"Canvas Orientation Memory" = "Nhớ hướng khung vẽ";
"Color Description Notifications" = "Báo tên màu";
"Disable Time-lapse" = "Tắt ghi tua nhanh";
"Drag and Drop export" = "Kéo thả để xuất";
"Feedback Sounds" = "Âm thanh phản hồi";
"Fit Canvas Inside Interface" = "Thu khung vẽ vừa giao diện";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "Quãng đường để đạt tốc độ tối đa";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "Định dạng tệp ưu tiên";
"Preferred image format" = "Định dạng ảnh ưu tiên";
"ProCraft" = "ProCraft";
"Simplified Undos" = "Hoàn tác đơn giản";
"Single Touch Gestures Companion" = "Bảng cử chỉ một ngón";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "Hỗ trợ chạm - Dùng vị trí chạm ban đầu";
STRINGS

  mkdir -p "$OUT/App/zh-Hans.lproj" "$OUT/Settings.bundle/zh-Hans.lproj"
  cat >"$OUT/App/zh-Hans.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "使用相机拍照，可以从照片中提取颜色并创建调色板。";
"ProCraft artwork" = "ProCraft 作品";
"ProCraft plugin" = "ProCraft 插件";
"Artwork, brushes and palettes" = "作品、笔刷和调色板";
"Pictures" = "图片";
"3D models" = "3D 模型";
"Layered artwork" = "分层作品";
"Brushes" = "笔刷";
"Palette" = "调色板";
STRINGS

  cat >"$OUT/Settings.bundle/zh-Hans.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "辅助功能";
"Canvas Orientation Memory" = "记住画布方向";
"Color Description Notifications" = "颜色名称提示";
"Disable Time-lapse" = "关闭延时录像";
"Drag and Drop export" = "拖放导出";
"Feedback Sounds" = "操作音效";
"Fit Canvas Inside Interface" = "将画布适配到界面内";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "达到最高速度所需距离";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "首选文件格式";
"Preferred image format" = "首选图像格式";
"ProCraft" = "ProCraft";
"Simplified Undos" = "简化撤销";
"Single Touch Gestures Companion" = "单指手势辅助栏";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "轻点辅助 - 以初始触点为准";
STRINGS

  mkdir -p "$OUT/App/zh-Hant.lproj" "$OUT/Settings.bundle/zh-Hant.lproj"
  cat >"$OUT/App/zh-Hant.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ProCraft";
"NSCameraUsageDescription" = "使用相機拍照，以照片中的顏色建立調色盤。";
"ProCraft artwork" = "ProCraft 作品";
"ProCraft plugin" = "ProCraft 外掛";
"Artwork, brushes and palettes" = "作品、筆刷和調色盤";
"Pictures" = "圖片";
"3D models" = "3D 模型";
"Layered artwork" = "分層作品";
"Brushes" = "筆刷";
"Palette" = "調色盤";
STRINGS

  cat >"$OUT/Settings.bundle/zh-Hant.lproj/Root.strings" <<'STRINGS'
"Accessibility" = "輔助功能";
"Canvas Orientation Memory" = "記住畫布方向";
"Color Description Notifications" = "顏色名稱提示";
"Disable Time-lapse" = "關閉縮時錄影";
"Drag and Drop export" = "拖放匯出";
"Feedback Sounds" = "操作音效";
"Fit Canvas Inside Interface" = "讓畫布符合介面內的空間";
"JPEG" = "JPEG";
"Maximum Speed Distance" = "達到最高速度所需距離";
"PNG" = "PNG";
"PSD" = "PSD";
"Preferred file format" = "首選檔案格式";
"Preferred image format" = "首選影像格式";
"ProCraft" = "ProCraft";
"Simplified Undos" = "簡化復原";
"Single Touch Gestures Companion" = "單指手勢輔助列";
"TIFF" = "TIFF";
"Tap Assistance - Initial Touch Location Support" = "點按輔助 - 以最初觸點為準";
STRINGS
fi

if [ "$TARGET" != widget ]; then
  for locale in es-419 es-ES; do
    mkdir -p "$OUT/App/$locale.lproj" "$OUT/Settings.bundle/$locale.lproj"
    cp "$OUT/App/es.lproj/InfoPlist.strings" "$OUT/App/$locale.lproj/InfoPlist.strings"
    cp "$OUT/Settings.bundle/es.lproj/Root.strings" "$OUT/Settings.bundle/$locale.lproj/Root.strings"
  done
fi

if [ "$TARGET" != app ]; then
  mkdir -p "$OUT/Widget/ar.lproj"
  cat >"$OUT/Widget/ar.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "آخر عمل فني";
STRINGS

  cat >"$OUT/Widget/ar.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "آخر عمل فني";
"Opens ProCraft at the artwork you worked on last." = "يفتح ProCraft على آخر عمل فني عدّلته.";
STRINGS

  mkdir -p "$OUT/Widget/bn.lproj"
  cat >"$OUT/Widget/bn.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "সাম্প্রতিক শিল্পকর্ম";
STRINGS

  cat >"$OUT/Widget/bn.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "সাম্প্রতিক শিল্পকর্ম";
"Opens ProCraft at the artwork you worked on last." = "শেষ যে শিল্পকর্মে কাজ করেছিলেন, ProCraft সেটি খুলবে।";
STRINGS

  mkdir -p "$OUT/Widget/de.lproj"
  cat >"$OUT/Widget/de.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Letztes Bild";
STRINGS

  cat >"$OUT/Widget/de.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Letztes Bild";
"Opens ProCraft at the artwork you worked on last." = "Öffnet das zuletzt bearbeitete Bild in ProCraft.";
STRINGS

  mkdir -p "$OUT/Widget/es.lproj"
  cat >"$OUT/Widget/es.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Última obra";
STRINGS

  cat >"$OUT/Widget/es.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "Abre en ProCraft la última obra que editaste.";
"Recent artwork" = "Última obra";
STRINGS

  mkdir -p "$OUT/Widget/fil.lproj"
  cat >"$OUT/Widget/fil.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Huling gawa";
STRINGS

  cat >"$OUT/Widget/fil.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "Binubuksan sa ProCraft ang huling gawang in-edit mo.";
"Recent artwork" = "Huling gawa";
STRINGS

  mkdir -p "$OUT/Widget/fr.lproj"
  cat >"$OUT/Widget/fr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Dernière création";
STRINGS

  cat >"$OUT/Widget/fr.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Dernière création";
"Opens ProCraft at the artwork you worked on last." = "Ouvre dans ProCraft la dernière création sur laquelle vous avez travaillé.";
STRINGS

  mkdir -p "$OUT/Widget/hi.lproj"
  cat >"$OUT/Widget/hi.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "पिछली कलाकृति";
STRINGS

  cat >"$OUT/Widget/hi.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "पिछली कलाकृति";
"Opens ProCraft at the artwork you worked on last." = "ProCraft में पिछली बार संपादित की गई कलाकृति खोलता है।";
STRINGS

  mkdir -p "$OUT/Widget/id.lproj"
  cat >"$OUT/Widget/id.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Karya terakhir";
STRINGS

  cat >"$OUT/Widget/id.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Karya terakhir";
"Opens ProCraft at the artwork you worked on last." = "Membuka karya yang terakhir Anda kerjakan di ProCraft.";
STRINGS

  mkdir -p "$OUT/Widget/it.lproj"
  cat >"$OUT/Widget/it.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Ultima opera";
STRINGS

  cat >"$OUT/Widget/it.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Ultima opera";
"Opens ProCraft at the artwork you worked on last." = "Apre in ProCraft l'ultima opera su cui hai lavorato.";
STRINGS

  mkdir -p "$OUT/Widget/ja.lproj"
  cat >"$OUT/Widget/ja.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "最近の作品";
STRINGS

  cat >"$OUT/Widget/ja.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "最近の作品";
"Opens ProCraft at the artwork you worked on last." = "ProCraftで最後に編集した作品を開きます。";
STRINGS

  mkdir -p "$OUT/Widget/ko.lproj"
  cat >"$OUT/Widget/ko.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "최근 작품";
STRINGS

  cat >"$OUT/Widget/ko.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "최근 작품";
"Opens ProCraft at the artwork you worked on last." = "ProCraft에서 마지막으로 편집한 작품을 엽니다.";
STRINGS

  mkdir -p "$OUT/Widget/mr.lproj"
  cat >"$OUT/Widget/mr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "शेवटची कलाकृती";
STRINGS

  cat >"$OUT/Widget/mr.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "शेवटची कलाकृती";
"Opens ProCraft at the artwork you worked on last." = "ProCraft मध्ये तुम्ही शेवटी संपादित केलेली कलाकृती उघडते.";
STRINGS

  mkdir -p "$OUT/Widget/ms.lproj"
  cat >"$OUT/Widget/ms.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Karya terakhir";
STRINGS

  cat >"$OUT/Widget/ms.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Karya terakhir";
"Opens ProCraft at the artwork you worked on last." = "Membuka karya yang kali terakhir anda sunting dalam ProCraft.";
STRINGS

  mkdir -p "$OUT/Widget/pa-Guru.lproj"
  cat >"$OUT/Widget/pa-Guru.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ਆਖਰੀ ਰਚਨਾ";
STRINGS

  cat >"$OUT/Widget/pa-Guru.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "ProCraft ਵਿੱਚ ਪਿਛਲੀ ਵਾਰ ਸੋਧੀ ਰਚਨਾ ਖੋਲ੍ਹਦਾ ਹੈ।";
"Recent artwork" = "ਆਖਰੀ ਰਚਨਾ";
STRINGS

  mkdir -p "$OUT/Widget/pl.lproj"
  cat >"$OUT/Widget/pl.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Ostatnia praca";
STRINGS

  cat >"$OUT/Widget/pl.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Ostatnia praca";
"Opens ProCraft at the artwork you worked on last." = "Otwiera ostatnią edytowaną pracę w ProCraft.";
STRINGS

  mkdir -p "$OUT/Widget/pt-BR.lproj"
  cat >"$OUT/Widget/pt-BR.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Arte recente";
STRINGS

  cat >"$OUT/Widget/pt-BR.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Arte recente";
"Opens ProCraft at the artwork you worked on last." = "Abre o ProCraft na última arte em que você trabalhou.";
STRINGS

  mkdir -p "$OUT/Widget/ru.lproj"
  cat >"$OUT/Widget/ru.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Последняя работа";
STRINGS

  cat >"$OUT/Widget/ru.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "Открывает в ProCraft работу, которую вы редактировали последней.";
"Recent artwork" = "Последняя работа";
STRINGS

  mkdir -p "$OUT/Widget/sw.lproj"
  cat >"$OUT/Widget/sw.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Mchoro wa mwisho";
STRINGS

  cat >"$OUT/Widget/sw.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "Hufungua ProCraft kwenye mchoro uliohariri mara ya mwisho.";
"Recent artwork" = "Mchoro wa mwisho";
STRINGS

  mkdir -p "$OUT/Widget/ta.lproj"
  cat >"$OUT/Widget/ta.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "அண்மைய படைப்பு";
STRINGS

  cat >"$OUT/Widget/ta.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "ProCraft இல் கடைசியாகத் திருத்திய படைப்பைத் திறக்கும்.";
"Recent artwork" = "அண்மைய படைப்பு";
STRINGS

  mkdir -p "$OUT/Widget/te.lproj"
  cat >"$OUT/Widget/te.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ఇటీవలి చిత్రం";
STRINGS

  cat >"$OUT/Widget/te.lproj/Localizable.strings" <<'STRINGS'
"Opens ProCraft at the artwork you worked on last." = "మీరు చివరిగా సవరించిన చిత్రాన్ని ProCraftలో తెరుస్తుంది.";
"Recent artwork" = "ఇటీవలి చిత్రం";
STRINGS

  mkdir -p "$OUT/Widget/th.lproj"
  cat >"$OUT/Widget/th.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "ผลงานล่าสุด";
STRINGS

  cat >"$OUT/Widget/th.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "ผลงานล่าสุด";
"Opens ProCraft at the artwork you worked on last." = "เปิดผลงานที่คุณแก้ไขล่าสุดใน ProCraft";
STRINGS

  mkdir -p "$OUT/Widget/tr.lproj"
  cat >"$OUT/Widget/tr.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Son çalışma";
STRINGS

  cat >"$OUT/Widget/tr.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Son çalışma";
"Opens ProCraft at the artwork you worked on last." = "ProCraft son düzenlediğiniz çalışmayı açar.";
STRINGS

  mkdir -p "$OUT/Widget/uk.lproj"
  cat >"$OUT/Widget/uk.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Остання робота";
STRINGS

  cat >"$OUT/Widget/uk.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Остання робота";
"Opens ProCraft at the artwork you worked on last." = "Відкриває в ProCraft роботу, яку ви редагували останньою.";
STRINGS

  mkdir -p "$OUT/Widget/ur.lproj"
  cat >"$OUT/Widget/ur.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "حالیہ فن پارہ";
STRINGS

  cat >"$OUT/Widget/ur.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "حالیہ فن پارہ";
"Opens ProCraft at the artwork you worked on last." = "ProCraft میں وہ فن پارہ کھولتا ہے جس پر آپ نے آخری بار کام کیا تھا۔";
STRINGS

  mkdir -p "$OUT/Widget/vi.lproj"
  cat >"$OUT/Widget/vi.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "Tác phẩm gần đây";
STRINGS

  cat >"$OUT/Widget/vi.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "Tác phẩm gần đây";
"Opens ProCraft at the artwork you worked on last." = "Mở tác phẩm bạn chỉnh sửa gần nhất trong ProCraft.";
STRINGS

  mkdir -p "$OUT/Widget/zh-Hans.lproj"
  cat >"$OUT/Widget/zh-Hans.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "最近的作品";
STRINGS

  cat >"$OUT/Widget/zh-Hans.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "最近的作品";
"Opens ProCraft at the artwork you worked on last." = "打开 ProCraft 中上次编辑的作品。";
STRINGS

  mkdir -p "$OUT/Widget/zh-Hant.lproj"
  cat >"$OUT/Widget/zh-Hant.lproj/InfoPlist.strings" <<'STRINGS'
"CFBundleDisplayName" = "最近的作品";
STRINGS

  cat >"$OUT/Widget/zh-Hant.lproj/Localizable.strings" <<'STRINGS'
"Recent artwork" = "最近的作品";
"Opens ProCraft at the artwork you worked on last." = "在 ProCraft 中開啟上次編輯的作品。";
STRINGS
fi
