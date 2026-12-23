<div align="center">

<img src="assets/banner.svg" alt="NANAININAI - نسخه بومی Rust" width="100%" />

<h1>NANAININAI</h1>

<p><strong>ابزار مدیریت شبکه محلی ویندوز</strong> &middot; <strong>نسخه بومی Rust</strong></p>

<p><em>مدیریت، عیب‌یابی و خودکارسازی شبکه محلی ویندوز به صورت بومی &mdash; با قدرت Rust.</em></p>

<p>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.80%2B-000000?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.80+"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&amp;logo=windows&amp;logoColor=white" alt="Windows 10 and Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-3FB950?style=flat-square" alt="License: MIT"></a>
  <a href="version.yml"><img src="https://img.shields.io/badge/version-1.0.0-58A6FF?style=flat-square" alt="version.yml: 1.0.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-58A6FF?style=flat-square" alt="Platform: Windows x64">
  <img src="https://img.shields.io/badge/arch-x86_64-8B949E?style=flat-square" alt="Architecture: x86_64">
</p>

<p>
  <a href=".github/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/ci.yml?style=flat-square&amp;label=CI" alt="CI workflow status"></a>
  <a href=".github/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/build.yml?style=flat-square&amp;label=windows%20build" alt="Windows build workflow status"></a>
  <a href=".github/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/release.yml?style=flat-square&amp;label=release%20workflow" alt="Release workflow status"></a>
  <a href="https://github.com/axshuri/Nanaininai/releases"><img src="https://img.shields.io/github/v/release/axshuri/Nanaininai?style=flat-square&amp;label=latest%20GitHub%20release" alt="Latest GitHub release"></a>
</p>

<p>
  <a href="https://github.com/axshuri/Nanaininai"><img src="https://img.shields.io/github/stars/axshuri/Nanaininai?style=flat-square&amp;label=stars" alt="GitHub stars"></a>
  <a href="https://github.com/axshuri/Nanaininai/forks"><img src="https://img.shields.io/github/forks/axshuri/Nanaininai?style=flat-square&amp;label=forks" alt="GitHub forks"></a>
  <a href="https://github.com/axshuri/Nanaininai/issues"><img src="https://img.shields.io/github/issues/axshuri/Nanaininai?style=flat-square&amp;label=open%20issues" alt="Open issues"></a>
</p>

<p>
  <a href="README.md">English</a> &middot; <strong>فارسی</strong> &middot; <a href="README.ru.md">Русский</a>
</p>

</div>

> **این ترجمه از [README.md](README.md) است. نسخه انگلیسی مرجع است.**
> هر تغییر در README انگلیسی باید در این فایل نیز اعمال شود.

> **وضعیت پروژه (۲۰۲۶-۱۲-۲۳).** نسخه بومی Rust (نسخه `1.0.0` در
> [`version.yml`](version.yml)) به صورت یک فضای کاری Cargo پیاده‌سازی شده است.
> مجموعه تست‌های خودکار (۱۳۸ تست) روی Linux و با یک پلتفرم ساختگی (mock) و
> در CI روی `windows-latest` با موفقیت اجرا می‌شود. لایه بومی ویندوز
> پیاده‌سازی شده و `lanagent.exe` اکنون توسط GitHub Actions روی Windows x64
> لینک و smoke-test شده است (خروجی `--version`: `Nanaininai v1.0.0` /
> `Rust Native Edition` / `Windows x64`). یک GitHub Release با نسخه `v1.0.0`
> شامل فایل اجرایی، آرشیو قابل‌حمل و checksumهای SHA-256 منتشر شده است.
> نسخه‌های قبلی (`v0.1.1`، `v0.1.2`) مربوط به پیاده‌سازی C# هستند. به
> [نقشه راه](#نقشه-راه) و [وضعیت پیاده‌سازی](docs/IMPLEMENTATION-STATUS.md)
> مراجعه کنید.

## فهرست

- [مقدمه](#مقدمه)
- [دانلود](#دانلود)
- [ویژگی‌ها](#ویژگیها)
- [تصاویر](#تصاویر)
- [معماری](#معماری)
- [نحوه کار](#نحوه-کار)
- [پشته فناوری](#پشته-فناوری)
- [نصب](#نصب)
- [استفاده](#استفاده)
- [CLI و TUI](#cli-و-tui)
- [امنیت](#امنیت)
- [ساخت و انتشار خودکار](#ساخت-و-انتشار-خودکار)
- [نقشه راه](#نقشه-راه)
- [مشارکت](#مشارکت)
- [مستندات](#مستندات)
- [مجوز](#مجوز)

## مقدمه

Nanaininai یک ابزار مدیریت شبکه محلی ویندوز است که در ترمینال اجرا می‌شود. این
ابزار یک رایانه با تنظیمات شبکه ناقص یا ناهماهنگ را به یک گره معتبر شبکه محلی
تبدیل می‌کند: اتصال IPv4 سالم، اشتراک فایل SMB و در صورت نیاز، درایوهای شبکه
متصل. برنامه به صورت یک فایل اجرایی، `lanagent.exe`، ارائه می‌شود و دارای یک
رابط کاربری ترمینال (TUI) تعاملی و یک CLI قابل اسکریپت‌نویسی است که هر دو از
یک لایه سرویس مشترک استفاده می‌کنند.

**مسئله‌ای که حل می‌کند.** راه‌اندازی دستی یک گروه کاری کوچک ویندوزی کند و
پرخطاست: آدرس‌های ثابت، دروازه، DNS، قوانین درست فایروال، سرویس‌های اشتراک
فایل، مجوزهای اشتراک، درایوهای شبکه و نام رایانه‌ها باید با هم هماهنگ باشند.
هر اشتباه باعث خطاهای اتصال دشوار می‌شود. Nanaininai سیستم را بررسی می‌کند،
هر یافته را توضیح می‌دهد، هر تغییر را برنامه‌ریزی می‌کند، تأیید صریح می‌گیرد و
نتیجه را بررسی می‌کند.

**برای چه کسانی.** مدیران سیستم، کارکنان فناوری اطلاعات مدارس و دفاتر کوچک،
تکنسین‌های آزمایشگاه و کاربران حرفه‌ای که رایانه‌های Windows 10/11 را برای یک
شبکه محلی آماده می‌کنند. این ابزار کنترل از راه دور نیست و شبکه‌های اینترنتی
را اسکن نمی‌کند.

**چرا Rust.** پیاده‌سازی اصلی C# / .NET 10 بدون تغییر در
[`legacy/csharp/`](legacy/csharp/) به عنوان مرجع رفتاری نگهداری می‌شود. بازنویسی
با Rust یک فایل اجرایی بومی واحد بدون نیاز به runtime دات‌نت تولید می‌کند، به
جای اجرای PowerShell، WMIC یا دستورات متنی، مستقیماً از Win32 از طریق
`windows-rs` استفاده می‌کند، ایمنی حافظه را در مرز FFI حفظ می‌کند و تست‌ها را
در همان سیستم ساخت برنامه اجرا می‌کند.

**معماری بومی ویندوز.** فراخوانی‌های پلتفرم در `nanaininai-windows` و پشت
رابط‌ها قرار دارند و `nanaininai-services` از آن‌ها استفاده می‌کند. منطق دامنه
در `nanaininai-core` هیچ وابستگی به ویندوز ندارد و روی هر سیستمی تست می‌شود.
روی ویندوز، برنامه از پلتفرم بومی استفاده می‌کند؛ سایر سیستم‌ها برای توسعه و
تست از پلتفرم ساختگی (stub) استفاده می‌کنند.

## دانلود

Nanaininai به صورت یک فایل اجرایی واحد Windows x64 به نام `lanagent.exe` توزیع
می‌شود. برای استفاده از یک ساخت منتشرشده نیازی به toolchain یا ابزارهای ساخت
Rust نیست.

### آخرین ساخت (GitHub Actions)

آخرین ساخت Windows x64 توسط گردش‌کار
[`build.yml`](.github/workflows/build.yml) تولید و به صورت artifact منتشر
می‌شود:

1. آخرین اجرای موفق گردش‌کار
   [Windows Release Build](https://github.com/axshuri/Nanaininai/actions/workflows/build.yml)
   را باز کنید.
2. به بخش **Artifacts** در خلاصه اجرا بروید.
3. artifact با نام `Nanaininai-Windows-x64` را دانلود کنید (یک فایل ZIP حاوی
   `lanagent.exe` و `SHA256SUMS.txt`).
4. آرشیو را استخراج کنید.
5. `lanagent.exe` را اجرا کنید.

یک artifact ساخت CI (`Nanaininai-CI-Windows-x64`) نیز توسط
[`ci.yml`](.github/workflows/ci.yml) برای هر push و pull request تولید می‌شود؛
فقط `lanagent.exe` را دارد و ۱۴ روز نگهداری می‌شود.

### انتشارهای رسمی

انتشارهای رسمی روی [صفحه GitHub Releases](https://github.com/axshuri/Nanaininai/releases)
منتشر می‌شوند. انتشار فعلی `v1.0.0` است:

| فایل | کاربرد |
|---|---|
| [`lanagent.exe`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/lanagent.exe) | فایل اجرایی Windows x64، ساخت release |
| [`Nanaininai-v1.0.0-Windows-x64.zip`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/Nanaininai-v1.0.0-Windows-x64.zip) | آرشیو قابل حمل: فایل اجرایی، README، LICENSE، SECURITY، CHANGELOG، RELEASE-PROCESS |
| [`SHA256SUMS.txt`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/SHA256SUMS.txt) | چک‌سام SHA-256 فایل اجرایی و آرشیو |

پیش از استفاده، فایل دانلودشده را بررسی کنید:

```powershell
Get-FileHash .\lanagent.exe -Algorithm SHA256
```

هش مورد انتظار برای `lanagent.exe` نسخه v1.0.0 برابر است با
`b48b275ec67d069e56778d762906df7b1286d7176141ab1a13a2d9ecef5d5118`.

## ویژگی‌ها

| ویژگی | توضیح | وضعیت | بررسی |
|---|---|---|---|
| داشبورد | نمای زنده رایانه، نسخه ویندوز، حالت مدیر، آداپتور، IPv4، دروازه، DNS، پروفایل شبکه، امتیاز سلامت شبکه محلی، هشدارها و مشکلات | پیاده‌سازی‌شده | تست‌های خودکار TUI و سرویس (mock) |
| مدیریت شبکه | مشاهده آداپتورها؛ IPv4 ثابت یا DHCP با CIDR یا ماسک، دروازه و DNS؛ اعتبارسنجی، پیش‌نمایش، تأیید، اعمال، نسخه پشتیبان برای بازگردانی | پیاده‌سازی‌شده | تست‌های core، CLI و TUI؛ مسیر اعمال در ویندوز فقط کامپایل شده است |
| برنامه‌ریز IP | پروفایل‌های قابل ویرایش شبکه محلی، تخصیص آدرس ثابت بدون تکرار، رزرو دروازه، اعتبارسنجی زیرشبکه، تولید نام میزبان. پروفایل همراه `SCHOOL-18-PC`: ۱۸ رایانه از `192.168.10.10` تا `192.168.10.27` با دروازه `192.168.10.1` | پیاده‌سازی‌شده | تست‌های core، CLI و TUI |
| کشف شبکه | اسکن زیرشبکه محلی با ICMP و بررسی SMB، نام میزبان، آدرس MAC، تأخیر و تشخیص حالت فقط-TCP؛ فقط زیرشبکه‌های خصوصی با سقف سخت `/22` | پیاده‌سازی‌شده | تست مرز امنیتی و حلقه اسکن (mock)؛ بررسی بومی فقط کامپایل شده است |
| عیب‌یابی | مجموعه ۱۱ تستی با وضعیت PASS/WARN/FAIL/SKIPPED، توضیح، جزئیات، اقدام پیشنهادی و کسر شفاف از امتیاز سلامت | پیاده‌سازی‌شده | تست‌های سرویس، CLI و TUI (mock) |
| بررسی شبکه محلی | یک گزارش شامل دستگاه‌ها، دسترس‌پذیری SMB، تعارض آدرس IP، دسترس‌پذیری دروازه و امتیاز سلامت | پیاده‌سازی‌شده | تست‌های سرویس، CLI و TUI (mock) |
| SMB | وضعیت کلاینت/سرور/SMB1، فهرست اشتراک‌ها با نمایش جداگانه مجوزهای اشتراک و NTFS، ساخت و حذف اشتراک، آزمون خواندن/نوشتن از راه دور. هرگز SMB1 یا `Everyone + Full Control` فعال نمی‌شود | پیاده‌سازی‌شده | تست‌های سرویس، CLI و TUI (mock)؛ مسیر بومی فقط کامپایل شده است |
| فایروال | وضعیت پروفایل‌های Domain/Private/Public و قوانین لازم (ICMPv4 Echo، SMB-In، Network Discovery)؛ فعال‌سازی هر بار یک قانون؛ کلید اصلی فقط با تأیید صریح | پیاده‌سازی‌شده | تست‌های سرویس، CLI و TUI (mock)؛ مسیر COM فقط کامپایل شده است |
| درایوهای شبکه | فهرست، اتصال (ماندگار یا موقت) و قطع درایوها با WNet؛ حروف D-Z؛ بدون رمز عبور در خط فرمان یا گزارش‌ها | پیاده‌سازی‌شده | تست‌های CLI و TUI (mock)؛ مسیر WNet فقط کامپایل شده است |
| نام‌گذاری رایانه | نام فعلی، تغییر نام با قوانین ویندوز و هشدار راه‌اندازی مجدد، بررسی گروه کاری/دامنه (هرگز به صورت خودکار تغییر نمی‌کند) | پیاده‌سازی‌شده | تست‌های CLI و TUI (mock)؛ API تغییر نام فقط کامپایل شده است |
| ثبت گزارش | رکوردهای JSONL ساختاریافته (`ts, level, op, target, old, new, result, error, confirmed, dryRun`)، فایل روزانه، فیلتر سطح، پاک‌سازی مقادیر محرمانه | پیاده‌سازی‌شده | تست‌های core، سرویس، CLI و TUI |
| CLI | رابط خودکارسازی برای همه خانواده‌های دستور، `--dry-run` سراسری، نام‌های مستعار و کدهای خروج | پیاده‌سازی‌شده | ۲۸ تست CLI و اجرای دستی روی سیستم غیر ویندوزی |
| TUI | رابط ۱۳ صفحه‌ای ratatui/crossterm با کارهای پس‌زمینه، پنجره‌ها، راهنمای زمینه‌ای و جریان ارتقای دسترسی | پیاده‌سازی‌شده | ۱۲ تست TUI با `TestBackend`؛ استفاده در ترمینال واقعی هنوز بررسی نشده است |

منظور از «تست‌های خودکار (mock)» اجرای منطق با `MockPlatform` (وضعیت سیستم در
حافظه به همراه ثبت اثرات جانبی) است، نه فراخوانی APIهای واقعی ویندوز. هیچ
ویژگی‌ای تا زمانی که روی ویندوز اجرا نشود «بررسی‌شده» علامت نمی‌خورد.

## تصاویر

تصاویر واقعی برنامه **هنوز در دسترس نیست**. رابط TUI هنوز روی ترمینال واقعی
ویندوز در این محیط توسعه اجرا نشده و ماکت به جای تصویر واقعی ارائه نمی‌شود.
پوشه جای‌گزین [`assets/screenshots/`](assets/screenshots/README.md) فایل‌های
برنامه‌ریزی‌شده را فهرست می‌کند:

```text
assets/screenshots/
├── dashboard.png
├── network.png
├── diagnostics.png
├── discovery.png
├── planner.png
├── firewall.png
└── smb.png
```

تصاویر پس از اجرای `lanagent.exe` روی Windows 10/11 افزوده می‌شوند.

## معماری

Nanaininai یک فضای کاری Cargo با شش crate است. CLI و TUI لایه‌های نمایشی نازکی
روی یک لایه سرویس مشترک هستند. منطق دامنه و کد پلتفرم جدا هستند تا قوانین
بدون ویندوز قابل تست باشند.

```mermaid
flowchart TD
    TUI["nanaininai-tui<br/>Ratatui + Crossterm TUI, 13 screens"]
    CLI["nanaininai-cli<br/>Clap CLI, lanagent.exe entry point"]
    Services["nanaininai-services<br/>Diagnostics, Fixes, Prepare-PC, Check LAN, Discovery, AgentContext"]
    Core["nanaininai-core<br/>IP math, Validation, Planner, Models, Health, Logging, Profiles"]
    Windows["nanaininai-windows<br/>Native Windows API layer via windows-rs"]
    OS["Windows 10 / 11"]
    Tests["nanaininai-tests<br/>138 automated tests + MockPlatform"]

    TUI --> Services
    CLI --> Services
    Services --> Core
    Services --> Windows
    Windows --> OS
    Tests -.-> Core
    Tests -.-> Services
    Tests -.-> CLI
    Tests -.-> TUI
```

| Crate | مسئولیت |
|---|---|
| `nanaininai-core` | منطق دامنه مستقل از پلتفرم: محاسبات IPv4، اعتبارسنج‌ها، فهرست‌های سفید ورودی، برنامه‌ریز IP، پروفایل‌های شبکه محلی، امتیاز سلامت، ثبت JSONL با پاک‌سازی مقادیر محرمانه، مدل‌ها و traitهای مشترک |
| `nanaininai-services` | سرویس‌های برنامه: موتور عیب‌یابی ۱۱ تستی، برنامه‌های اصلاح، خط لوله Prepare-PC، Check LAN، حلقه اسکن و مرز امنیتی کشف، محافظ تغییرات، `AgentContext`، `StubPlatform`، `MockPlatform` |
| `nanaininai-windows` | پیاده‌سازی بومی ویندوز (`cfg(windows)`): آداپتورهای IP Helper، فایروال COM، SMB از طریق SCM/رجیستری، اشتراک‌ها و ACLها با NetAPI32، درایوها با WNet، کشف با ICMP، نام‌گذاری رایانه، ارتقای دسترسی UAC |
| `nanaininai-tui` | رابط ترمینال با Ratatui + Crossterm: ۱۳ صفحه، پنجره‌ها، تم، کارهای پس‌زمینه، بازگردانی ترمینال و قلاب panic |
| `nanaininai-cli` | تعریف و اجرای دستورهای Clap، پرسش‌های تأیید، فایل اجرایی `lanagent.exe` |
| `nanaininai-tests` | تست‌های یکپارچه بین crateها: تطابق با C#، سرویس‌ها، CLI و TUI |

قوانین ساختار: `nanaininai-core` هرگز به کد ویندوز وابسته نیست؛ سرویس‌ها فقط
به traitها وابسته‌اند؛ TUI هیچ منطق شبکه یا پیکربندی سیستم ندارد؛ CLI و TUI
هر دو سرویس‌های یکسانی را صدا می‌زنند.

## نحوه کار

هر تغییر پیکربندی از یک خط لوله پیروی می‌کند. Prepare-PC همه مراحل را اجرا
می‌کند؛ دستورهای منفرد بخش مربوط به خود را اجرا می‌کنند.

```mermaid
flowchart TD
    A["SCAN"] --> B["DIAGNOSE"]
    B --> C["PLAN"]
    C --> D["CONFIRM"]
    D --> E["APPLY"]
    E --> F["VERIFY"]
    F --> G["REPORT"]
```

| مرحله | کاری که انجام می‌شود |
|---|---|
| **SCAN** | خواندن وضعیت زنده سیستم: آداپتورها، IPv4، دروازه، DNS، سرویس‌ها، قوانین فایروال، اشتراک‌ها، پروفایل شبکه |
| **DIAGNOSE** | اجرای مجموعه ۱۱ تستی؛ تولید PASS / WARN / FAIL / SKIPPED با توضیح، جزئیات، اقدام و کسر امتیاز |
| **PLAN** | ساخت فهرست کامل تغییرات برنامه‌ریزی‌شده. Prepare-PC فقط اصلاحات ایمن را در نظر می‌گیرد: قوانین لازم فایروال، اشتراک فایل، و تغییر پروفایل Public به Private در شبکه محلی مورد اعتماد |
| **CONFIRM** | نمایش کامل برنامه همراه با هشدارها. هیچ تغییری بدون پاسخ صریح `yes` / `Y` اعمال نمی‌شود |
| **APPLY** | بررسی حالت مدیر، تأیید و پرچم dry-run، سپس انجام فقط تغییرات تأییدشده |
| **VERIFY** | خواندن دوباره وضعیت پس از اعمال و گزارش نتیجه |
| **REPORT** | نمایش موفقیت، هشدار یا خطا و ثبت یک رکورد JSONL |

**پیش‌نمایش و تأیید صریح اجباری هستند.** محافظ لایه سرویس هر تغییری را رد
می‌کند اگر عملیات dry-run باشد، کاربر تأیید نکرده باشد یا برنامه با دسترسی
مدیر اجرا نشده باشد. `--dry-run` همان مسیر کد را طی می‌کند و پیش از هر تغییری
متوقف می‌شود؛ برنامه را چاپ می‌کند و اعلام می‌کند که تغییری انجام نشده است.

## پشته فناوری

| هدف | فناوری | توضیح |
|---|---|---|
| زبان | Rust (edition 2021، حداقل نسخه 1.80) | ابزار پایدار (stable) |
| APIهای ویندوز | `windows` 0.101 (`windows-rs`) | IP Helper، فایروال COM، NetAPI32، WNet، SCM، Shell |
| TUI | `ratatui` 0.30 + `crossterm` 0.29 | ۱۳ صفحه، پنجره‌ها، تست با `TestBackend` |
| CLI | `clap` 4 (derive) | خانواده‌های دستور اصلی، `--dry-run` سراسری |
| سریال‌سازی | `serde` 1 + `serde_json` 1 | پروفایل‌های شبکه محلی و گزارش‌های JSONL |
| خطاها | `thiserror` 2 | خطاهای نوع‌دار با پیام‌های قابل فهم |
| تاریخ/زمان | `chrono` 0.4 | زمان ثبت گزارش و نام فایل گزارش |
| اعتبارسنجی | `regex` 1 | فهرست‌های سفید ورودی |
| ساخت | فضای کاری Cargo، پروفایل release با LTO، strip و `panic = "abort"` | هدف `x86_64-pc-windows-msvc` |
| خودکارسازی | GitHub Actions (`ci.yml`، `build.yml`، `release.yml`)، مدیر نسخه با Python 3 | به [ساخت و انتشار خودکار](#ساخت-و-انتشار-خودکار) مراجعه کنید |
| ثبت گزارش | ثبت‌کننده JSONL سفارشی در `nanaininai-core` | crateهای `tracing` استفاده نمی‌شوند |

## نصب

### پیش‌نیازها

- Windows 10 یا Windows 11، نسخه x64 (ساخت `x86_64-pc-windows-msvc`).
- دسترسی مدیر فقط برای عملیاتی که به آن نیاز دارند. عیب‌یابی فقط-خواندنی،
  برنامه‌ریزی و پیش‌نمایش در حالت LIMITED کار می‌کنند.
- برای ساخت از منبع: Rust پایدار (1.80+)، زنجیره ابزار MSVC و Windows SDK
  (Visual Studio 2022 Build Tools با بار کاری Desktop development with C++) و
  Python 3.9+ برای اسکریپت مدیر نسخه.

### از نسخه انتشار

فایل‌های انتشار در [صفحه GitHub Releases](https://github.com/axshuri/Nanaininai/releases)
منتشر می‌شوند:

| فایل | کاربرد |
|---|---|
| `lanagent.exe` | فایل اجرایی Windows x64، ساخت release |
| `Nanaininai-vX.Y.Z-Windows-x64.zip` | آرشیو قابل حمل: فایل اجرایی، README، LICENSE، SECURITY، CHANGELOG، RELEASE-PROCESS |
| `SHA256SUMS.txt` | چک‌سام SHA-256 فایل اجرایی و آرشیو |

> نسخه Rust اکنون با نام `Nanaininai v1.0.0` منتشر شده است (به بخش
> [دانلود](#دانلود) و [صفحه GitHub Releases](https://github.com/axshuri/Nanaininai/releases)
> مراجعه کنید). نسخه‌های قبلی (`v0.1.1` و `v0.1.2`) از پیاده‌سازی قبلی C#
> ساخته شده‌اند.

پیش از استفاده، فایل دانلودشده را بررسی کنید:

```powershell
Get-FileHash .\lanagent.exe -Algorithm SHA256
```

### ساخت از منبع

```powershell
git clone https://github.com/axshuri/Nanaininai.git
cd Nanaininai
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

فایل اجرایی در این مسیر ساخته می‌شود:

```text
target\x86_64-pc-windows-msvc\release\lanagent.exe
```

اطلاعات ساخت اختیاری برای صفحه About:

```powershell
$env:NANAININAI_BUILD_DATE = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd")
$env:NANAININAI_GIT_COMMIT = (git rev-parse --short HEAD)
cargo build --release --target x86_64-pc-windows-msvc
```

این فایل فقط به DLLهای سیستمی ویندوز وابسته است. به runtime دات‌نت و
redistributable ویژوال C++ نیازی ندارد. به صورت استاتیک لینک نمی‌شود و ادعا
نمی‌شود که مستقل از DLLهای سیستمی ویندوز است. برای جزئیات به
[راهنمای ساخت](docs/BUILD.md) مراجعه کنید.

## استفاده

برای رابط TUI تعاملی بدون آرگومان اجرا کنید، یا برای خودکارسازی از دستور
استفاده کنید:

```powershell
lanagent --version
lanagent scan
lanagent diagnose
lanagent health
lanagent prepare --dry-run
lanagent checklan
lanagent plan
lanagent network show
lanagent firewall status
lanagent smb status
lanagent shares list
lanagent drive list
lanagent logs
```

خروجی `lanagent --version` روی ساخت Windows x64:

```text
Nanaininai v1.0.0
Rust Native Edition
Windows x64
```

اجرای `lanagent` بدون آرگومان در ویندوز TUI را باز می‌کند. روی سیستم غیر
ویندوزی پیام اطلاع‌رسانی چاپ می‌کند و با کد ۱ خارج می‌شود.

### مرجع دستورها

| دستور | کاربرد |
|---|---|
| `lanagent` | اجرای رابط TUI تعاملی (فقط ویندوز) |
| `lanagent --version`، `lanagent -V` | چاپ نسخه، ویرایش و پلتفرم هدف |
| `lanagent scan [cidr]` | کشف دستگاه‌ها در زیرشبکه محلی (فقط خصوصی، حداکثر `/22`) |
| `lanagent diagnose` | اجرای مجموعه ۱۱ تستی؛ کد خروج ۲ اگر تستی FAIL شود |
| `lanagent health` | نمایش امتیاز سلامت شبکه محلی و همه کسرها |
| `lanagent prepare [--dry-run]` | اجرای Prepare-PC: SCAN، DIAGNOSE، PLAN، CONFIRM، APPLY، VERIFY، REPORT |
| `lanagent checklan [cidr]` | گزارش کامل شبکه محلی: دستگاه‌ها، بررسی SMB، تعارض‌ها، دروازه، سلامت (نام مستعار `check-lan`) |
| `lanagent plan [--profile <name>]` | برنامه تخصیص IP برای یک پروفایل؛ پیش‌فرض اولین پروفایل (`SCHOOL-18-PC`) |
| `lanagent network show` | پیکربندی IPv4 همه آداپتورها |
| `lanagent network validate <ip>/<prefix-or-mask> [gateway] [dns] [alt-dns]` | اعتبارسنجی پیکربندی ثابت بدون هیچ تغییری |
| `lanagent network apply <ip>/<prefix-or-mask> [gateway] [dns] [alt-dns]` | اعتبارسنجی، پیش‌نمایش، تأیید، اعمال و بررسی (با `--dry-run`) |
| `lanagent network rollback` | نمایش آخرین نسخه پشتیبان ذخیره‌شده یا پیکربندی فعلی |
| `lanagent firewall status` | وضعیت پروفایل‌ها و قوانین لازم همراه با راهنما |
| `lanagent firewall enable "<rule name>"` | فعال‌سازی یک قانون مشخص از قوانین لازم (با `--dry-run`) |
| `lanagent firewall on` / `lanagent firewall off` | کلید اصلی همه پروفایل‌های فایروال (نیازمند تأیید) |
| `lanagent smb status` | وضعیت SMB کلاینت/سرور/SMB1، اشتراک فایل و کشف شبکه |
| `lanagent shares list` (نام مستعار `share list`) | اشتراک‌ها با نمایش جداگانه مجوزهای اشتراک و NTFS |
| `lanagent share test <\\host\share> [--write]` | آزمون خواندن از راه دور و در صورت نیاز آزمون نوشتن با فایل موقت |
| `lanagent drive list` (نام مستعار `drives list`) | درایوهای شبکه متصل |
| `lanagent logs [--level info\|warn\|error\|all] [--limit N]` | رکوردهای اخیر گزارش و مسیر فایل گزارش |
| `lanagent menu` | منوی تعاملی مدیر در حالت محدود |
| `lanagent help [command]` | راهنمای تولیدشده دستورها |

`--dry-run` یک پرچم سراسری است و همه دستورهای تغییردهنده آن را می‌پذیرند.
کدهای خروج: `0` موفقیت، `1` خطا یا لغو، `2` خطای clap یا FAIL در عیب‌یابی.

### نمونه‌ها

```powershell
# اعتبارسنجی یک پیکربندی ثابت و سپس پیش‌نمایش آن
lanagent network validate 192.168.10.10/24 192.168.10.1 192.168.10.1
lanagent --dry-run network apply 192.168.10.10/24 192.168.10.1 192.168.10.1 8.8.8.8

# اسکن شبکه محلی /24، اجرای بررسی کامل، مشاهده فایروال و اشتراک‌ها
lanagent scan 192.168.10.0/24
lanagent checklan 192.168.10.0/24
lanagent firewall status
lanagent shares list

# فعال‌سازی یک قانون لازم فایروال و آزمون نوشتن روی یک اشتراک
lanagent firewall enable "File and Printer Sharing (Echo Request - ICMPv4-In)"
lanagent share test \\192.168.10.20\SchoolShare --write
```

نمونه خروجی `lanagent plan` (اجرا روی Linux با پلتفرم ساختگی):

```text
Profile: SCHOOL-18-PC
[WARN] Allocated addresses 192.168.10.10 - 192.168.10.27; remember to configure the matching range on the switch/router DHCP exclusions if present.

NETWORK PLANNER
Network: 192.168.10.0/24

Gateway              192.168.10.1  (gateway)
SCHOOL-PC-01         192.168.10.10
SCHOOL-PC-02         192.168.10.11
...
SCHOOL-PC-18         192.168.10.27
```

نمونه خروجی اعتبارسنجی:

```text
[PASS] configuration is valid.
```

```text
[FAIL] 192.168.10.0/24 is the network or broadcast address of its subnet and cannot be assigned to a host.
[WARN] No preferred DNS configured; hostname resolution may fail.
```

## CLI و TUI

رابط TUI دارای ۱۳ صفحه است: داشبورد، پیکربندی شبکه، برنامه‌ریز IP، کشف شبکه،
عیب‌یابی، بررسی شبکه محلی، SMB / اشتراک‌ها، فایروال، درایوهای شبکه، نام‌گذاری
رایانه، گزارش‌ها، تنظیمات و درباره. هر صفحه به همان سرویس‌های CLI متصل است.
کارهای کند (عیب‌یابی، اسکن، بررسی شبکه، آزمون اشتراک، تغییرات تأییدشده) در
رشته‌های پس‌زمینه اجرا می‌شوند؛ نوار پایین هنگام کار، نشانگر چرخشی و
`RUNNING N background task(s)` را نشان می‌دهد.

### کلیدهای سراسری

| کلید | عملکرد |
|---|---|
| `Tab` / `Shift+Tab` | جابه‌جایی تمرکز بین نوار کناری و محتوای صفحه |
| `Up` / `Down` | حرکت انتخاب در نوار کناری یا صفحه فعال |
| `Enter` / `Right` (نوار کناری) | باز کردن صفحه انتخاب‌شده و تمرکز روی محتوا |
| `1`-`9` (نوار کناری) | پرش به صفحه‌های ۱ تا ۹ (داشبورد تا درایوهای شبکه) |
| `F5` | بارگذاری دوباره صفحه فعلی (برنامه‌ریز و گزارش‌ها داده خود را بارگذاری می‌کنند) |
| `?` | راهنمای زمینه‌ای صفحه فعال؛ بستن با `Esc` یا `Enter` |
| `Esc` | خروج از حالت ویرایش یا بازگشت تمرکز به نوار کناری |
| `q` (نوار کناری) | خروج با پنجره تأیید (`y` / `Y` / `Enter` تأیید می‌کند) |
| `Ctrl+C` | خروج فوری |
| `e` / `E` (نوار کناری) | باز کردن پنجره ارتقای دسترسی |

### پنجره‌ها و حالت مدیر

| پنجره | کلیدها |
|---|---|
| تأیید | `y` / `Y` / `Enter` برنامه نمایش‌داده‌شده را اعمال می‌کند؛ `n` / `N` / `Esc` بدون تغییر لغو می‌کند |
| پیام | `Enter`، `Esc`، `Space`، `y` یا `Y` پنجره را می‌بندد |
| ارتقای دسترسی | `R` راه‌اندازی مجدد به عنوان مدیر (اعلان UAC ویندوز)؛ `C` ادامه در حالت فقط-خواندنی؛ `Q` / `Esc` لغو |
| راهنما | بستن با `Esc` یا `Enter` |

نوار پایین همیشه حالت فعلی را نشان می‌دهد: `ADMIN` یا `LIMITED (read-only)`.
اگر برنامه بدون دسترسی مدیر اجرا شود، ابتدا یک پنجره بومی نمایش می‌دهد:
راه‌اندازی مجدد به عنوان مدیر، ادامه در حالت فقط-خواندنی، یا خروج. در حالت
LIMITED، هر عملیات تغییردهنده به جای اعمال، پنجره ارتقای دسترسی را باز می‌کند.
ارتقای دسترسی هرگز بی‌صدا نیست.

### کلیدهای هر صفحه

| صفحه | کلیدها |
|---|---|
| **داشبورد** | `r` یا `F5` برای تازه‌سازی اطلاعات سیستم، عیب‌یابی و امتیاز سلامت |
| **پیکربندی شبکه** | `Enter` ویرایش فیلد یا اجرای عمل انتخاب‌شده؛ `Left` / `Right` انتخاب آداپتور یا تغییر Static/DHCP؛ `f` بارگذاری مقادیر آداپتور، `m` تغییر Static/DHCP، `v` اعتبارسنجی، `p` پیش‌نمایش برنامه، `a` اعمال، `d` اجرای خشک، `r` نسخه پشتیبان |
| **برنامه‌ریز IP** | `Up` / `Down` انتخاب پروفایل؛ `Enter` یا `p` برنامه‌ریزی؛ `e` ویرایش؛ `n` پروفایل جدید؛ `s` ذخیره (تأیید)؛ `x` حذف (تأیید)؛ در حالت ویرایش `Up` / `Down` بین فیلدها و `Enter` / `Esc` پایان ویرایش |
| **کشف شبکه** | `c` ویرایش CIDR زیرشبکه (`Enter` ذخیره و شروع اسکن، `Esc` لغو)؛ `s` اسکن |
| **عیب‌یابی** | `Up` / `Down` انتخاب تست؛ `r` یا `F5` اجرای دوباره همه تست‌ها؛ `f` اعمال اصلاح پیشنهادی (تأیید)؛ `d` اجرای خشک اصلاح |
| **بررسی شبکه محلی** | `Up` / `Down` و `PageUp` / `PageDown` پیمایش؛ `r` اجرای بررسی؛ `s` ذخیره گزارش در Desktop (یا پوشه فعلی) |
| **SMB / اشتراک‌ها** | `r` یا `F5` بارگذاری دوباره؛ `e` فعال‌سازی اشتراک فایل و چاپگر (تأیید)؛ `n` فرم اشتراک جدید (`Up` / `Down` فیلدها، `Left` / `Right` چرخش دسترسی Read/Change/Full، `Enter` بازبینی و تأیید، `Esc` لغو)؛ `x` حذف اشتراک (تأیید)؛ `t` آزمون اشتراک از راه دور (`Tab` تغییر خواندن / خواندن+نوشتن، `Enter` اجرا، `Esc` لغو) |
| **فایروال** | `r` یا `F5` بارگذاری دوباره؛ `e` فعال‌سازی قانون انتخاب‌شده (تأیید)؛ `d` اجرای خشک؛ `m` کلید اصلی همه پروفایل‌ها (تأیید) |
| **درایوهای شبکه** | `r` یا `F5` بارگذاری دوباره؛ `m` فرم اتصال (حرف، مسیر مقصد، ماندگاری؛ `Enter` روی ردیف متنی بازبینی و تأیید؛ `Enter` / `Left` / `Right` روی ماندگاری تغییر وضعیت؛ `Esc` لغو)؛ `x` قطع درایو انتخاب‌شده (تأیید) |
| **نام‌گذاری رایانه** | `e` ویرایش نام جدید؛ `Enter` اعتبارسنجی و بازبینی؛ `a` اعمال تغییر نام (تأیید)؛ `Esc` لغو ویرایش |
| **گزارش‌ها** | `Up` / `Down` و `PageUp` / `PageDown` پیمایش؛ `l` چرخش فیلتر سطح؛ `r` بارگذاری دوباره |
| **تنظیمات** | `Up` / `Down` انتخاب؛ `Enter`، `Space`، `Left` یا `Right` تغییر مقدار: مهلت اسکن (۵۰۰ / ۱۰۰۰ / ۲۰۰۰ / ۳۰۰۰ میلی‌ثانیه)، بارگذاری خودکار در شروع، فیلتر سطح گزارش |
| **درباره** | فقط-خواندنی: نسخه، ویرایش، فایل اجرایی، پروفایل ساخت، تاریخ ساخت، کامیت git، معماری و پلتفرم هدف، پشتیبان، حالت، خلاصه امنیتی |

## امنیت

جزئیات کامل در [امنیت](docs/SECURITY.md) آمده است. تضمین‌های اصلی:

- **کمترین دسترسی.** حالت LIMITED فقط-خواندنی است: عیب‌یابی، مشاهده،
  برنامه‌ریزی، پیش‌نمایش، اجرای خشک و کشف شبکه محلی. اعمال تغییرات نیازمند حالت
  ADMIN است. ارتقای دسترسی از اعلان UAC ویندوز استفاده می‌کند و هرگز بی‌صدا
  نیست.
- **APIهای بومی ویندوز.** آداپتورها، فایروال، SMB، اشتراک‌ها، درایوها،
  نام‌گذاری و کشف شبکه از `windows-rs` استفاده می‌کنند. هیچ PowerShell، WMIC،
  CMD یا فرمان پوسته دلخواهی اجرا نمی‌شود. یک استثنای مستند: تخصیص ماندگار
  IPv4/DHCP به صورت مستقیم و با آرگومان‌های اعتبارسنجی‌شده `netsh.exe` را صدا
  می‌زند، چون API عمومی مناسب Win32 در دسترس نیست؛ DNS از
  `SetInterfaceDnsSettings` با جایگزین `netsh` استفاده می‌کند.
- **تأیید صریح.** اعتبارسنجی -> پیش‌نمایش -> تأیید -> اعمال -> بررسی. ورودی
  غیرتعاملی CLI هرگز خودکار تأیید نمی‌کند. محافظ سرویس تغییرات را در حالت
  dry-run، عدم تأیید یا عدم دسترسی مدیر رد می‌کند.
- **اجرای خشک.** `--dry-run` و اقدام‌های اجرای خشک TUI هرگز سیستم را تغییر
  نمی‌دهند؛ برنامه را چاپ می‌کنند و اعلام می‌کنند که تغییری انجام نشده است.
- **بازگردانی.** پیش از اعمال پیکربندی شبکه، پیکربندی قبلی به عنوان نسخه
  پشتیبان ذخیره می‌شود تا `lanagent network rollback` آن را نمایش دهد.
- **پاک‌سازی مقادیر محرمانه.** رمز عبور در خط فرمان، در گزارش‌ها یا در حافظه
  متنی ذخیره نمی‌شود. اتصال درایو از اعتبارنامه ورود فعلی ویندوز استفاده
  می‌کند؛ ویندوز ممکن است خودش درخواست رمز کند. مقادیر محرمانه در گزارش‌ها پاک
  می‌شوند و ظرف اعتبارنامه هنگام حذف، حافظه را صفر می‌کند.
- **ایمنی SMB.** SMB1 هرگز فعال نمی‌شود. اشتراک با `Everyone + Full Control`
  رد می‌شود. مجوزهای اشتراک و NTFS جداگانه نمایش داده می‌شوند و مجوزهای NTFS
  هنگام ساخت اشتراک به صورت خودکار تغییر نمی‌کنند.
- **ایمنی فایروال.** پروفایل‌های فایروال هرگز به صورت خودکار غیرفعال
  نمی‌شوند و Prepare-PC هرگز فایروال را خاموش نمی‌کند. فقط سه قانون لازم
  (ICMPv4 Echo، SMB-In، Network Discovery) به صورت جداگانه فعال می‌شوند. تنها
  راه غیرفعال‌سازی پروفایل‌ها، کلید اصلی با دسترسی مدیر و تأیید صریح است.
- **مرز اسکن زیرشبکه محلی.** کشف شبکه فقط زیرشبکه‌های خصوصی
  (`10.0.0.0/8`، `172.16.0.0/12`، `192.168.0.0/16`) را می‌پذیرد، بازه‌های
  بزرگ‌تر را به بلوک `/22` حاوی آدرس محدود می‌کند (حداکثر ۱۰۲۲ میزبان) و
  بازه‌های عمومی، loopback یا نامعتبر را پیش از ارسال هر بسته رد می‌کند.
- **ایمنی گروه کاری.** عضویت گروه کاری/دامنه فقط بررسی می‌شود و هرگز به صورت
  خودکار تغییر نمی‌کند.

## ساخت و انتشار خودکار

سه گردش‌کار GitHub Actions بررسی‌ها و انتشار را خودکار می‌کنند. هر سه
گردش‌کار اکنون روی شاخه پیش‌فرض (`main`) با موفقیت اجرا شده‌اند و نشان‌های
وضعیت بالا آخرین اجراها را نشان می‌دهند. گردش‌کار release نسخه `Nanaininai v1.0.0`
را منتشر کرد.

| گردش‌کار | محرک | کارها |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | ارسال به شاخه‌های توسعه، درخواست‌های ادغام، اجرای دستی | بررسی نسخه، `cargo fmt --check`، clippy (میزبان و هدف ویندوز)، تست‌ها، ساخت release ویندوز، بررسی PE x64، اجرای واقعی `lanagent.exe --version`، فایل CI. هرگز نسخه منتشر نمی‌کند |
| [`build.yml`](.github/workflows/build.yml) | اجرای دستی | ساخت release ویندوز x64، بررسی فایل اجرایی، بررسی `--version`، فایل SHA-256، فایل `Nanaininai-Windows-x64` |
| [`release.yml`](.github/workflows/release.yml) | اجرای دستی با `confirm: RELEASE`، یا ارسال برچسب `vX.Y.Z` | تست‌ها، ساخت، بررسی فایل اجرایی، بسته‌بندی ZIP، چک‌سام، یادداشت انتشار از کامیت‌ها، ساخت برچسب، GitHub Release، بررسی فایل‌های پیوست |

```mermaid
flowchart TD
    A["Push to development branch / Pull request"] --> B["CI workflow (ci.yml)"]
    B --> C["fmt, clippy, tests"]
    C --> D["Windows x64 release build"]
    D --> E["CI artifact - no release"]

    M["Manual build.yml dispatch"] --> N["Nanaininai-Windows-x64 artifact"]

    R["Approved release.yml dispatch (confirm: RELEASE) or vX.Y.Z tag"] --> T["Tests, build, binary validation"]
    T --> U["ZIP + SHA256SUMS.txt"]
    U --> V["Tag + GitHub Release + asset verification"]
```

**نسخه‌گذاری.** فایل [`version.yml`](version.yml) تنها مرجع نسخه است. این
نسخه با `Cargo.toml` فضای کاری همگام است و همه crateها از
`version.workspace = true` ارث می‌برند. برنامه مقدار `CARGO_PKG_VERSION` را
می‌خواند تا `--version`، صفحه About، برچسب انتشار و نام آرشیو یکسان بمانند.

```text
version-manager.py show      # چاپ نسخه فعلی و هدف
version-manager.py check     # اعتبارسنجی version.yml و همگامی با Cargo.toml
version-manager.py propose   # فقط-خواندنی: دسته‌بندی Conventional Commits از آخرین برچسب
version-manager.py apply     # نیازمند --approve یا NANAININAI_RELEASE_APPROVED=1
```

**فایل‌های انتشار.** `lanagent.exe`، `Nanaininai-vX.Y.Z-Windows-x64.zip` و
`SHA256SUMS.txt`. عنوان انتشار: `Nanaininai vX.Y.Z`. برچسب: `vX.Y.Z`.

**محافظ‌ها.** نسخه‌ها هرگز از درخواست‌های ادغام یا ساخت‌های ناموفق منتشر
نمی‌شوند. انتشار دستی ورودی دقیق `RELEASE` را لازم دارد. مجوز
`contents: write` فقط به job انتشار داده می‌شود. گروه‌های هم‌زمانی گردش‌کار و
job مانع انتشار هم‌زمان تکراری می‌شوند. نسخه موجود هرگز بازنویسی و برچسب موجود
هرگز دوباره استفاده نمی‌شود. خطا در تست‌ها، بررسی فایل اجرایی یا بررسی فایل‌های
پیوست انتشار را متوقف می‌کند.

جزئیات انتشار، روش بازگردانی و مجوزها در
[فرایند انتشار](docs/RELEASE-PROCESS.md) آمده است.

## نقشه راه

- [x] بررسی مخزن و نقشه مهاجرت از C# به Rust
- [x] فضای کاری Rust، منطق دامنه و مجموعه ۱۳۸ تستی خودکار (پلتفرم ساختگی)
- [x] آداپتورهای بومی ویندوز پیاده‌سازی و برای `x86_64-pc-windows-msvc` کامپایل شده‌اند
- [x] تطابق CLI: همه خانواده‌های دستور، نام‌های مستعار و `--dry-run` سراسری
- [x] TUI با ۱۳ صفحه، پنجره‌ها، راهنمای زمینه‌ای و کارهای پس‌زمینه (تست رندر با `TestBackend`)
- [x] اطلاعات نسخه و `scripts/version-manager.py`
- [x] گردش‌کارهای GitHub Actions نوشته شده‌اند (`ci.yml`، `build.yml`، `release.yml`)
- [x] اولین اجرای CI ویندوز: `lanagent.exe` لینک شد و تست‌ها و بررسی `--version` روی `windows-latest` گذشت
- [ ] بررسی واقعی لایه بومی ویندوز در زمان اجرا (smoke-test در CI؛ اعتبارسنجی گسترده‌تر در انتظار)
- [ ] سناریوهای یکپارچه چند رایانه‌ای A، B و C ([تست یکپارچه](docs/INTEGRATION-TESTING.md))
- [ ] بررسی TUI در ترمینال واقعی و تصاویر واقعی
- [x] اولین انتشار Rust در GitHub (`Nanaininai v1.0.0`)

## مشارکت

۱. مخزن را fork کنید و از `main` یک شاخه موضوعی بسازید، مثلاً
   `feat/tui-firewall-columns` یا `fix/ip-validator`.
۲. از معماری موجود پیروی کنید: قوانین دامنه در `nanaininai-core`، هماهنگی در
   `nanaininai-services`، فراخوانی APIهای ویندوز در `nanaininai-windows` و فقط
   نمایش در TUI و CLI. منطق کسب‌وکار را به TUI اضافه نکنید.
۳. قوانین امنیتی را حفظ کنید: بدون اجرای پوسته، بدون غیرفعال‌سازی خودکار
   فایروال، بدون SMB1، بدون اشتراک `Everyone + Full Control`، بدون اسکن خارج
   از زیرشبکه‌های خصوصی محلی و بدون رمز عبور در آرگومان‌ها یا گزارش‌ها.
۴. از Conventional Commits استفاده کنید (`feat:`، `fix:`، `docs:`، `chore:` و
   غیره). تغییرات ناسازگار با `!` یا خط `BREAKING CHANGE:` مشخص می‌شوند. مدیر
   نسخه پیشنهاد انتشار را از همین عنوان‌ها استخراج می‌کند.
۵. پیش از ارسال درخواست ادغام، بررسی‌ها را اجرا کنید:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nanaininai-windows -p nanaininai-cli -p nanaininai-tui --target x86_64-pc-windows-msvc -- -D warnings
cargo test --workspace
python scripts/version-manager.py check
```

روی Linux یا macOS به جای `python` از `python3` استفاده کنید و اگر Rust با
rustup نصب شده، پیش از دستورهای `cargo` این خط را اجرا کنید:
`export PATH="$HOME/.cargo/bin:$PATH"`. قالب‌بندی، clippy و هر ۱۳۸ تست در حال حاضر روی Linux موفق هستند؛
دستور clippy هدف ویندوز فقط بررسی نوع است، نه لینک کامل.

۶. مستندات مربوط را به‌روز کنید (از جمله `README.fa.md` و `README.ru.md` هنگام
   تغییر رفتار کاربری) و README انگلیسی را مرجع نگه دارید.
۷. یک درخواست ادغام باز کنید و تغییر، بررسی‌های اجراشده و هر بررسی ویندوزی که
   نتوانستید انجام دهید را توضیح دهید.

## مستندات

| سند | محتوا |
|---|---|
| [معماری](docs/ARCHITECTURE.md) | ساختار فضای کاری، مرزهای crate، نگاشت APIهای بومی، هم‌زمانی و مدیریت ترمینال |
| [بررسی مهاجرت](docs/RUST-MIGRATION-AUDIT.md) | بررسی پیاده‌سازی اصلی C# و نگاشت اجزا از C# به Rust |
| [تطابق ویژگی‌ها](docs/FEATURE-PARITY.md) | فهرست تطابق ویژگی‌به‌ویژگی و موارد حل‌نشده |
| [وضعیت پیاده‌سازی](docs/IMPLEMENTATION-STATUS.md) | جدول وضعیت و سطوح بررسی |
| [امنیت](docs/SECURITY.md) | مدل دسترسی، خط لوله تغییرات، فایروال، SMB، اسکن، اعتبارنامه‌ها و محدودیت‌ها |
| [تست یکپارچه](docs/INTEGRATION-TESTING.md) | پوشش تست خودکار و سناریوهای دستی ویندوز A، B و C |
| [راهنمای ساخت](docs/BUILD.md) | مراحل ساخت بازتولیدپذیر، اطلاعات ساخت، وابستگی‌های زمان اجرا و وضعیت بررسی |
| [فرایند انتشار](docs/RELEASE-PROCESS.md) | سیاست نسخه‌گذاری، قوانین کامیت، گردش‌کارها، فایل‌های انتشار و بازگردانی |
| [تغییرات](docs/CHANGELOG.md) | تاریخچه انتشار |

ترجمه‌ها: [English](README.md) &middot; [Русский](README.ru.md). README انگلیسی
مرجع است.

## مجوز

Nanaininai تحت [مجوز MIT](LICENSE) منتشر می‌شود.

پیاده‌سازی اصلی C# در [`legacy/csharp/`](legacy/csharp/) به عنوان مرجع رفتاری
نگهداری می‌شود و بخشی از ساخت Rust نیست. crateهای شخص ثالث مجوزهای خود را
دارند.
