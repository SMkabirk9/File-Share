# Filezy

একই Wi-Fi বা LAN-এ থাকা সব কম্পিউটার ও ফোনের মধ্যে ফাইল আর প্রিন্টার শেয়ার করার বিনামূল্যের সফটওয়্যার। ইন্টারনেট লাগে না, কোনো অ্যাকাউন্ট লাগে না, ফাইল আপনার নেটওয়ার্কের বাইরে যায় না।

- **উইন্ডোজ:** ইনস্টল করলেই নেটওয়ার্কের অন্য Filezy পিসিগুলো নিজে থেকে দেখা যায়।
- **Android অ্যাপ:** ফোনের বাছাই করা ছবি, ভিডিও, ফাইল বা ফোল্ডার শেয়ার করা যায়।
- **যেকোনো ফোনের ব্রাউজার (iPhone-ও):** QR কোড স্ক্যান করলেই চলে, অ্যাপ লাগে না।

## ইনস্টল

**উইন্ডোজ ১০ বা ১১:** `Filezy_1.0.0_x64-setup.exe` চালান। ইনস্টলারটি এখনো কোনো প্রতিষ্ঠানের নামে সাইন করা নয়, তাই উইন্ডোজ নীল পর্দায় সতর্ক করতে পারে। তখন **More info**, তারপর **Run anyway** চাপুন। প্রতিটি পিসিতে একবার করে ইনস্টল করতে হবে।

**Android ৮ বা নতুন:** `Filezy-1.0.0.apk` ফোনে নিয়ে খুলুন এবং চাইলে এই উৎস থেকে ইনস্টলের অনুমতি দিন।

**iPhone বা অ্যাপ ছাড়া যেকোনো ফোন:** পিসিতে “ফোন যুক্ত করুন” চেপে QR কোডটি ফোনের ক্যামেরায় স্ক্যান করুন।

নতুন সংস্করণ নিজে থেকে নামে না; নতুন ইনস্টলার আগেরটির ওপরেই চালালে হয়, সেটিংস থেকে যায়।

## কে কী দেখতে পাবে

প্রতিটি পিসির মালিক নিজে ঠিক করেন:

| মোড | অন্যরা যা দেখে |
|---|---|
| সবার জন্য খোলা | সব ড্রাইভ, ডেস্কটপ ও ফাইল |
| শুধু যা বেছে দেব | কেবল বাছাই করা ফোল্ডার, ফাইল বা ড্রাইভ |
| পাসওয়ার্ড দিয়ে সব খোলা | পাসওয়ার্ড জানলে সব, না জানলে কিছুই না |

শুরুতে অন্যরা শুধু দেখতে ও কপি করতে পারে। বদলানো ও মোছার অনুমতি মালিক আলাদা করে দিতে পারেন, আর মোছা ফাইল রিসাইকেল বিনে যায়।

## যা যা করা যায়

ফাইল ও ফোল্ডার কপি (থামানো, আবার চালানো, সংযোগ গেলে নিজে থেকে বাকিটা), সরাসরি পাঠানো, লেখা ও লিংক পাঠানো, কপি না করেই ছবি, ভিডিও, গান ও PDF দেখা, পুরো পিসিতে খোঁজা, USB ড্রাইভ শেয়ার, এবং নেটওয়ার্কের যে কারও প্রিন্টারে ড্রাইভার ছাড়াই প্রিন্ট (PDF, ছবি, লেখা; Word ও Excel-এর জন্য প্রিন্টারের পিসিতে Office বা LibreOffice লাগে)।

## কাজ না করলে

- দুটি ডিভাইসই একই রাউটারে থাকতে হবে, “Guest” Wi-Fi-তে নয়।
- উইন্ডোজে নেটওয়ার্ক “Private” হতে হবে। “Public” থাকলে Filezy নিজেই জানায় এবং এক চাপে বদলে দেয়।
- তবুও না দেখা গেলে “ঠিকানা দিয়ে যোগ করুন”।

## For developers

| Folder | What it is |
|---|---|
| `core` | The engine (Rust): finding devices, encrypted transfers, access rules, printing, and the interface's web server |
| `ui` | The interface (Svelte), shared by the Windows window, phone browsers and the Android app |
| `desktop` | The Windows program and installer (Tauri 2) |
| `android` | The Android app (Kotlin around the same engine) |
| `tests` | Tests that use the real programs together |

```sh
cd ui && npm ci && npm run build && cd ..
cargo test -p filezy-core                 # engine
cargo build -p filezy-core && node tests/ui.mjs   # interface, needs Playwright and ffmpeg
python desktop/get_pdfium.py && cd desktop && npm ci && npx tauri build   # on Windows
```

Filezy devices talk over TLS on port 47800 and recognise each other by certificate. Phone browsers use plain HTTP on port 47801, because browsers do not trust a certificate made at home; anyone on the same Wi-Fi could in theory read that traffic. It can be turned off in the settings.

MIT licence. PDF printing uses PDFium.
