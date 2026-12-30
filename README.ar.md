<div align="center">

<img src="package/Assets/Square44x44Logo.targetsize-256.png" width="96" alt="شعار Clickzy">

# Clickzy

**كل مشاريع Claude Code بضغطة يمين.**

<p dir="rtl">اضغط بالزر الأيمن في Windows 11 واختر المشروع، فيفتح في تبويب خاص به:<br>
داخل مجلده الصحيح، وبلونه واسمه.</p>

[![Latest version](https://img.shields.io/github/v/release/aBuZyad/Clickzy?label=version&color=4338E0)](https://github.com/aBuZyad/Clickzy/releases/latest)
[![Tests](https://github.com/aBuZyad/Clickzy/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/aBuZyad/Clickzy/actions/workflows/ci.yml)
![Windows 11](https://img.shields.io/badge/Windows-11-4338E0)
[![License: MIT or Apache 2.0](https://img.shields.io/badge/license-MIT%20or%20Apache%202.0-4338E0)](LICENSE-MIT)

### [تنزيل الأداة لنظام Windows 11](https://github.com/aBuZyad/Clickzy/releases/latest)

مجانية ومفتوحة المصدر · [English](README.md) · **العربية**

<img src="doc/images/demo-ar.webp" width="830" alt="ضغطة يمين، ثم Clickzy، ثم اختيار المشروع، فيفتح في تبويب ملوّن">

</div>

<div dir="rtl">

## لماذا؟

فتح المشروع يعني عادةً أن تفتح الطرفية، وتصل إلى المجلد، ثم تكتب `claude`، ويتكرر ذلك مرات كل يوم.
مع Clickzy يصبح هذا كله اختيارًا واحدًا من قائمة تستخدمها أصلًا.

## ماذا تقدّم لك؟

- **مشاريعك جاهزة في القائمة.** تجدها الأداة تلقائيًا من سجل Claude Code، ويمكنك إضافة أي مجلد آخر.
- **الأحدث أولًا.** ثبّت المفضّلة في الأعلى وأخفِ ما لا تحتاجه، وتجد البقية في **Other projects**.
- **لون واسم ثابتان لكل تبويب**، فتعرف دائمًا في أي مشروع أنت.
- **يبدأ Claude تلقائيًا**، أو أي أمر تختاره: أمر واحد لكل المشاريع، أو أمر خاص بكل مشروع.
- **أوامرك المتكررة في قائمة Tools**، مثل فحص الاتصال، بضغطة واحدة.
- **رسائل واضحة.** إذا تعذر فتح مشروع، أخبرتك الأداة بالسبب.

</div>

<div align="center">
<img src="doc/images/menu.webp" width="620" alt="رسم لقائمة Clickzy وفيها الإعدادات والأدوات وخمسة مشاريع ملوّنة">
</div>

<div dir="rtl">

## التثبيت

تحتاج إلى **Windows 11** و**Windows Terminal** و**Claude Code**، مع استخدامه في مشروع واحد على الأقل.

1. نزّل ملف `Clickzy-vX.Y.Z-Setup.exe` من [صفحة أحدث إصدار](https://github.com/aBuZyad/Clickzy/releases/latest) وافتحه.
2. اضغط **Install**، ثم **Yes** عندما يطلب Windows موافقتك.
3. اضغط بالزر الأيمن على أي مجلد أو على سطح المكتب، واختر **Clickzy**.

**إذا ظهرت رسالة Windows protected your PC:** اضغط **More info** ثم **Run anyway**. سببها أن البرنامج غير موقّع
بشهادة مدفوعة. ويمكنك [التأكد من الملف بنفسك](README.md#check-a-download).

**التحديث:** يظهر في القائمة سطر **Update available**. افتح ملف Setup الجديد، وستبقى إعداداتك.<br>
**الإزالة:** افتح Setup واختر **Remove**، أو استخدم Windows Settings ثم Apps.

## اضبطها كما تحب

اختر **Settings** من القائمة. علامة **?** بجانب الخيار تشرح معناه.

</div>

<div align="center">
<img src="doc/images/settings-tools.png" width="700" alt="صفحة Tools في الإعدادات وفيها ثلاثة أوامر">
<br><br>
</div>

<div dir="rtl">

| الصفحة | ما يمكنك تغييره |
|---|---|
| General | ما يحدث عند فتح مشروع، وعدد المشاريع الأخيرة، والمظهر |
| Projects | اسم المشروع ولونه وأيقونته وأمره، وتثبيته أو إخفاؤه، وإضافة مجلد |
| Tools | أوامرك الخاصة: الاسم والأمر واللون والترتيب |
| Colors | قائمة الألوان |
| About | رقم الإصدار والتحديثات وسجل الأخطاء ومجلد الإعدادات |

## أسئلة شائعة

<details>
<summary><b>هل ترسل الأداة مشاريعي إلى أي جهة؟</b></summary>

لا، مشاريعك تبقى على جهازك. تتصل الأداة بالإنترنت لغرض واحد: تسأل GitHub مرة في اليوم عن وجود إصدار أحدث،
ولا ترسل شيئًا عنك أو عن مشاريعك. ويمكنك إيقاف ذلك.
</details>

<details>
<summary><b>لماذا تطلب موافقة المسؤول عند التثبيت؟</b></summary>

لا يثبّت Windows هذا النوع من الحزم إلا إذا كان يثق بالشهادة التي وُقّعت بها. يضيف ملف التثبيت هذه الشهادة إلى
**Trusted People** في جهازك، وهذا يحتاج إلى موافقتك.
</details>

<details>
<summary><b>لا أجد أحد مشاريعي في القائمة، ماذا أفعل؟</b></summary>

ابحث عنه في **Other projects**. فإن لم تجده، افتح **Settings** ثم **Projects** وأضف مجلده. ويظهر المشروع تلقائيًا
بعد أن تستخدم Claude Code فيه.
</details>

<details>
<summary><b>هل الأداة من Anthropic؟</b></summary>

لا. Clickzy أداة مستقلة من BuZyad Labs تعمل مع Claude Code.
</details>

## للمطورين

الأداة مكتوبة بلغة Rust ومغلّفة بصيغة MSIX، ويبني GitHub كل إصدار ويوقّعه من هذا الكود مباشرة. التفاصيل بالإنجليزية:

- [طريقة العمل، مع رسم توضيحي](README.md#how-it-works)
- [البناء من الكود](README.md#build-from-source)
- [التأكد من ملف التنزيل](README.md#check-a-download)
- [سجل التغييرات](CHANGELOG.md)

وجدت مشكلة أو عندك فكرة؟ [اكتبها هنا](https://github.com/aBuZyad/Clickzy/issues).

## الرخصة

اختر ما يناسبك: [MIT](LICENSE-MIT) أو [Apache 2.0](LICENSE-APACHE).

هذه أداة مستقلة وليست من منتجات Anthropic.

</div>
