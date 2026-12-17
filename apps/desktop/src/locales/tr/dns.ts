/** Turkish for the dns screens, keyed by the English text. */
export const dns: Record<string, string> = {
  "Clear these network caches?": "Bu ağ önbellekleri temizlensin mi?",
  "Clear this network cache?": "Bu ağ önbelleği temizlensin mi?",
  "This changes nothing in your settings: it only empties lists the system keeps to save time, and they fill again on their own. macOS asks for your administrator password first.":
    "Bu işlem ayarlarınızda hiçbir şeyi değiştirmez; yalnızca sistemin zaman kazanmak için tuttuğu listeleri boşaltır ve bu listeler kendiliğinden yeniden dolar. macOS önce yönetici parolanızı ister.",
  "This changes nothing in your settings: it only empties lists the system keeps to save time, and they fill again on their own. Windows may ask to allow the change first.":
    "Bu işlem ayarlarınızda hiçbir şeyi değiştirmez; yalnızca sistemin zaman kazanmak için tuttuğu listeleri boşaltır ve bu listeler kendiliğinden yeniden dolar. Windows önce değişikliğe izin vermenizi isteyebilir.",
  "Netwend runs dscacheutil -flushcache and restarts mDNSResponder, the part of macOS that looks up names. Every name this computer has looked up is forgotten.":
    "Netwend, dscacheutil -flushcache komutunu çalıştırır ve macOS'ta alan adlarını çözen mDNSResponder hizmetini yeniden başlatır. Bu bilgisayarın daha önce çözdüğü tüm alan adları unutulur.",
  "Netwend runs ipconfig /flushdns. Every name this computer has looked up is forgotten.":
    "Netwend, ipconfig /flushdns komutunu çalıştırır. Bu bilgisayarın daha önce çözdüğü tüm alan adları unutulur.",
  "The next visit to each site asks the DNS server again, so the first page or app connection can take a few milliseconds to a second longer.":
    "Her siteye bir sonraki girişte DNS sunucusuna yeniden sorulur; bu yüzden ilk sayfa ya da uygulama bağlantısı birkaç milisaniye ile bir saniye kadar daha uzun sürebilir.",
  "Sites that moved to a new address are found at the new one.": "Adresi değişen siteler yeni adreslerinde bulunur.",
  "Connections already open, such as a call or a download, carry on.": "Görüşme ya da indirme gibi açık bağlantılar kesilmeden devam eder.",
  "Netwend runs arp -a -d, which deletes every entry in the table that links addresses on your network to devices, the router included.":
    "Netwend, arp -a -d komutunu çalıştırır. Bu komut, ağınızdaki adresleri cihazlarla eşleştiren tablodaki tüm kayıtları, router dahil, siler.",
  "Netwend runs netsh interface ip delete arpcache, which deletes every entry in the table that links addresses on your network to devices, the router included.":
    "Netwend, netsh interface ip delete arpcache komutunu çalıştırır. Bu komut, ağınızdaki adresleri cihazlarla eşleştiren tablodaki tüm kayıtları, router dahil, siler.",
  "This computer asks again which device has each address; for a moment, usually under a second, traffic may pause.":
    "Bilgisayar, hangi adresin hangi cihaza ait olduğunu yeniden sorar; bu sırada trafik kısa bir süre, genellikle bir saniyeden az, duraklayabilir.",
  "A game, call or stream may stutter briefly; downloads carry on.": "Oyun, görüşme ya da yayın kısa bir an takılabilir; indirmeler devam eder.",
  "Useful after changing routers or networks, or when a device on your network can't be reached.":
    "Router ya da ağ değiştirdikten sonra veya ağınızdaki bir cihaza ulaşılamadığında işe yarar.",
  "What happens next": "Sonrasında ne olur",
  "Nothing is deleted from your files, browsers or apps, and no setting needs putting back.":
    "Dosyalarınızdan, tarayıcılarınızdan ya da uygulamalarınızdan hiçbir şey silinmez ve geri alınması gereken bir ayar yoktur.",
  // DNS
  "WARP's resolver": "WARP'ın çözümleyicisi",
  "This computer's resolver": "Bu bilgisayarın çözümleyicisi",
  "Choose the DNS servers this computer uses, and compare how resolvers answer.":
    "Bu bilgisayarın kullandığı DNS sunucularını seçin ve çözümleyicilerin nasıl yanıt verdiğini karşılaştırın.",
  Comparison: "Karşılaştırma",
  Comparing: "Karşılaştırılıyor",
  "Compare again": "Tekrar karşılaştır",
  "{resolver} sends {name} to {addresses}, an address none of the public resolvers give. That can mean the name is filtered on your network.":
    "{resolver}, {name} adını {addresses} adresine yönlendiriyor; genel çözümleyicilerin hiçbiri bu adresi vermiyor. Bu, adın ağınızda filtrelendiği anlamına gelebilir.",
  Resolver: "Çözümleyici",
  Address: "Adres",
  "Median answer time": "Medyan yanıt süresi",
  Median: "Medyan",
  Answered: "Yanıtlanan",
  "Each resolver is asked directly, over plain DNS on UDP port 53, for the same five names; the expandable rows show each one. Popular names usually come from the resolver's cache, which is what browsing sees too. A local resolver such as WARP's answers from this computer, so it is always fastest. A different DNS server gets around filtering that works through DNS only; blocks that inspect traffic itself are not affected by it.":
    "Her çözümleyiciye aynı beş ad, UDP 53 numaralı bağlantı noktasından düz DNS ile doğrudan sorulur; açılan satırlar her birini gösterir. Popüler adlar genellikle çözümleyicinin önbelleğinden gelir; tarayıcı da aynısını görür. WARP'ınki gibi yerel bir çözümleyici bu bilgisayardan yanıt verir, bu yüzden her zaman en hızlısıdır. Farklı bir DNS sunucusu yalnızca DNS üzerinden çalışan filtrelemeyi aşar; trafiğin kendisini inceleyen engellemeler bundan etkilenmez.",
  "Fastest public": "En hızlı genel",
  "In use": "Kullanımda",
  none: "yok",
  "No such name": "Böyle bir ad yok",
  "No IPv4 address": "IPv4 adresi yok",
  "Copy addresses": "Adresleri kopyala",
  "from your network": "ağdan otomatik",
  "Changing DNS servers is only supported on macOS so far. The comparison below works everywhere.":
    "DNS sunucularını değiştirmek şimdilik yalnızca macOS'ta destekleniyor. Aşağıdaki karşılaştırma her yerde çalışır.",
  Automatic: "Otomatik",
  "Network’s own": "Ağın kendi sunucuları",
  Custom: "Özel",
  "Any address": "Herhangi bir adres",
  "DNS servers": "DNS sunucuları",
  "for {service}": "({service} için)",
  "In use:": "Kullanımda:",
  "Up to four addresses, such as 1.1.1.1, 9.9.9.9": "En fazla dört adres, örneğin 1.1.1.1, 9.9.9.9",
  "Custom DNS servers": "Özel DNS sunucuları",
  "WARP is on and answers DNS itself, so these servers take effect once WARP is off.":
    "WARP açık ve DNS'i kendisi yanıtlıyor; bu sunucular WARP kapatılınca geçerli olur.",
  "Use automatic": "Otomatiği kullan",
  "Use these servers": "Bu sunucuları kullan",
  Cancel: "İptal",
  "macOS may ask for your password.": "macOS parolanızı isteyebilir.",
  "DNS cache cleared": "DNS önbelleği temizlendi",
  "Names this computer already looked up stay cached.": "Bu bilgisayarın daha önce sorguladığı adlar önbellekte kalır.",
  "Clearing…": "Temizleniyor…",
  "Clear the DNS cache": "DNS önbelleğini temizle",
  "Restore {servers}": "Geri yükle: {servers}",
  "Netwend changed the DNS servers of {service}. Restore puts back what was there before, even after a restart.":
    "Netwend, {service} bağlantısının DNS sunucularını değiştirdi. Geri yükle, yeniden başlatmadan sonra bile önceki ayarları geri getirir.",

  // DNS preset notes, from the backend
  "Fast, logs kept for 24 hours": "Hızlı, kayıtlar 24 saat tutulur",
  "Widely used": "Yaygın olarak kullanılır",
  "Blocks known malicious domains": "Bilinen zararlı alan adlarını engeller",
  "Blocks ads and trackers": "Reklamları ve izleyicileri engeller",

  // Encrypted DNS
  Testing: "Test ediliyor",
  "Test again": "Tekrar test et",
  "Encrypted DNS": "Şifreli DNS",
  "On. This computer's lookups go to {provider} over HTTPS, where the network can't read or change them.":
    "Açık. Bu bilgisayarın sorguları HTTPS üzerinden {provider} ile çözülüyor; ağ bunları okuyamaz ya da değiştiremez.",
  "the chosen provider": "seçilen sağlayıcı",
  "On Windows 11, set these servers above, then choose DNS over HTTPS in Settings, Network & internet, your connection, DNS server assignment.":
    "Windows 11'de bu sunucuları yukarıdan ayarlayın, ardından Ayarlar > Ağ ve internet > bağlantınız > DNS sunucusu ataması bölümünde HTTPS üzerinden DNS'i seçin.",
  "Off. Lookups travel unencrypted, so the network can read them and answer for them.":
    "Kapalı. Sorgular şifrelenmeden gider; ağ bunları okuyabilir ve onların yerine yanıt verebilir.",
  "Turn off": "Kapat",
  "One step left in System Settings.": "Sistem Ayarları'nda bir adım kaldı.",
  "Open General, then Device Management, double-click the Netwend profile and choose Install. Netwend notices when it's done.":
    "Genel'i, ardından Aygıt Yönetimi'ni açın, Netwend profiline çift tıklayın ve Yükle'yi seçin. İşlem bitince Netwend bunu fark eder.",
  "Fastest here": "Burada en hızlı",
  Unreachable: "Ulaşılamıyor",
  Use: "Kullan",
  "Each provider is asked for tedem.dev over HTTPS; the time includes setting up the secure connection, which happens once and is then reused. A provider marked unreachable is likely blocked on this network.":
    "Her sağlayıcıya HTTPS üzerinden tedem.dev sorulur; süre, bir kez kurulup sonra yeniden kullanılan güvenli bağlantının kurulumunu da içerir. Ulaşılamıyor olarak işaretlenen bir sağlayıcı büyük olasılıkla bu ağda engellenmiştir.",
  "While WARP is connected it answers lookups itself, already encrypted; the profile matters when WARP is off.":
    "WARP bağlıyken sorguları zaten şifreli olarak kendisi yanıtlar; profil, WARP kapalıyken önem taşır.",

  // DoH provider notes, from the backend
  "Fast nearly everywhere; keeps no logs that identify you.": "Neredeyse her yerde hızlı; sizi tanımlayan kayıt tutmaz.",
  "Widely reachable; Google keeps short-lived logs.": "Hemen her yerden erişilebilir; Google kısa süreli kayıt tutar.",
  "Blocks known malware domains; a Swiss non-profit.": "Bilinen kötü amaçlı yazılım alan adlarını engeller; İsviçreli, kâr amacı gütmeyen bir kuruluş.",
  "Blocks ads and trackers for every app.": "Tüm uygulamalar için reklamları ve izleyicileri engeller.",

  // Diagnostics
  Diagnostics: "Tanılama",
  "Look at each connection up close, and test a host by hand.":
    "Her bağlantıya yakından bakın ve bir sunucuyu elle test edin.",
  Checking: "Kontrol ediliyor",
  "Run check": "Kontrol et",
  "Connection check": "Bağlantı kontrolü",
  "No answer": "Yanıt yok",
  Host: "Sunucu",
  Sent: "Gönderim",
  Result: "Sonuç",
  Time: "Süre",
  Checked: "Kontrol zamanı",
  Status: "Durum",
  Mode: "Mod",
  "Turned on by": "Açan",
  "Through the running proxy": "Çalışan proxy üzerinden",
  Directly: "Doğrudan",
  "HTTPS answered": "HTTPS yanıt verdi",
  "Netwend; Stop puts the old settings back": "Netwend; Durdur eski ayarları geri getirir",
  "You, or WARP itself": "Siz ya da WARP'ın kendisi",
  "Test a host": "Sunucu test et",
  "Connection time": "Bağlantı süresi",
  "Opens a TCP connection to port 443 five times and times each. This is setup time, not ping.":
    "443 numaralı bağlantı noktasına beş kez TCP bağlantısı açar ve her birinin süresini ölçer. Bu ping değil, kurulum süresidir.",
  Test: "Test et",
  "DNS lookup": "DNS sorgusu",
  "Asks this computer's resolver. A cached answer comes back fast; it shows that the name resolves.":
    "Bu bilgisayarın çözümleyicisine sorar. Önbellekteki bir yanıt hızlı gelir; adın çözümlendiğini gösterir.",
  "Look up": "Sorgula",
  "This installation": "Bu kurulum",
  Version: "Sürüm",
  Engine: "Motor",
  "Running {profile} ({mode})": "{profile} çalışıyor ({mode})",
  Stopped: "Durduruldu",
  "Listening on": "Dinlenen adres",
  Adapter: "Bağdaştırıcı",
  "Config file": "Yapılandırma dosyası",
  "State file": "Durum dosyası",
  "Not created yet; defaults are in use.": "Henüz oluşturulmadı; varsayılanlar kullanılıyor.",
  "Copy host": "Sunucuyu kopyala",
  "Copy {term}": "Kopyala: {term}",
  "{title}: host": "{title}: sunucu",
  "Couldn't find {host}: {error}": "{host} bulunamadı: {error}",
  "None of {sent} connections to {host} opened: {error}": "{host} sunucusuna yapılan {sent} bağlantının hiçbiri açılmadı: {error}",
  "average, {connected} of {sent} opened to": "ortalama, {sent} bağlantıdan {connected} tanesi açıldı:",
  "Each attempt, in order": "Sırasıyla her deneme",
  Failed: "Başarısız",
  Fastest: "En hızlı",
  Slowest: "En yavaş",
  Jitter: "Jitter",
  "{count} address in": "{count} adres, süre",
  "{count} addresses in": "{count} adres, süre",
  "Copy address": "Adresi kopyala",
  "{count} bytes": "{count} bayt",
  "Netwend's files": "Netwend'in dosyaları",
  "These folders and everything in them will be deleted:": "Bu klasörler ve içindeki her şey silinecek:",
  "Netwend stops and your profiles go back to the defaults. This can't be undone. The app itself stays; to remove it, move it to the Trash.":
    "Netwend durur ve profilleriniz varsayılanlara döner. Bu işlem geri alınamaz. Uygulamanın kendisi kalır; kaldırmak için Çöp Sepeti'ne taşıyın.",
  Deleting: "Siliniyor",
  "Delete files": "Dosyaları sil",
  "Netwend's files are deleted. It is running with default settings.":
    "Netwend'in dosyaları silindi. Varsayılan ayarlarla çalışıyor.",
  "Netwend has no files on this computer.": "Netwend'in bu bilgisayarda dosyası yok.",
  "Settings, and files left by earlier versions. You'll see the list before anything is deleted.":
    "Ayarlar ve önceki sürümlerden kalan dosyalar. Herhangi bir şey silinmeden önce listeyi göreceksiniz.",
  "Remove Netwend's files": "Netwend'in dosyalarını kaldır",
  "Network caches": "Ağ önbellekleri",
  "DNS cache": "DNS önbelleği",
  "Names already looked up. Clear it after changing DNS servers, or when a site still goes to an old address.":
    "Daha önce sorgulanan adlar. DNS sunucularını değiştirdikten sonra ya da bir site hâlâ eski bir adrese gidiyorsa temizleyin.",
  "Local network cache": "Yerel ağ önbelleği",
  "Addresses of devices on your network, such as the router (ARP). Clear it after changing routers or networks. Connections may pause for a moment.":
    "Ağınızdaki cihazların, örneğin yönlendiricinin adresleri (ARP). Yönlendirici ya da ağ değiştirdikten sonra temizleyin. Bağlantılar bir anlığına duraklayabilir.",
  "Cleared {time}": "Temizlendi ({time})",
  "Caches fill again on their own, so there is nothing to undo. macOS asks for your password.":
    "Önbellekler kendiliğinden yeniden dolar, bu yüzden geri alınacak bir şey yoktur. macOS parolanızı ister.",
  Clearing: "Temizleniyor",
  "Clear caches": "Önbellekleri temizle",

  // Mode names (describe.ts), shown in Diagnostics
  Global: "Genel",
  "Per app": "Uygulama bazlı",
  Rules: "Kurallar",

  // Profiles
  Profiles: "Profiller",
  "How Netwend carries traffic: every app or only the ones you choose, through its proxy or through WARP.":
    "Netwend trafiği nasıl taşır: tüm uygulamalar ya da yalnızca seçtikleriniz, kendi proxy'si ya da WARP üzerinden.",
  "New profile": "Yeni profil",
  Default: "Varsayılan",
  On: "Açık",
  None: "Yok",
  Reaches: "Kapsam",
  "Chosen apps": "Seçilen uygulamalar",
  Nothing: "Hiçbiri",
  "Whole computer": "Tüm bilgisayar",
  Voice: "Ses",
  Direct: "Doğrudan",
  Carried: "Taşınıyor",
  Apps: "Uygulamalar",
  "Edit apps": "Uygulamaları düzenle",
  Disconnect: "Bağlantıyı kes",
  "Install Cloudflare WARP first": "Önce Cloudflare WARP'ı yükleyin",
  "Rules aren't available yet": "Kurallar henüz kullanılamıyor",
  "Stops what runs now first": "Önce şu an çalışanı durdurur",
  "Starts this profile": "Bu profili başlatır",
  "Starting {name}": "{name} başlatılıyor",
  "Switch to this": "Buna geç",
  Connect: "Bağlan",
  "What netwend start uses": "netwend start komutunun kullandığı profil",
  "Make default": "Varsayılan yap",
  "Delete {name}?": "{name} silinsin mi?",
  Keep: "Vazgeç",
  Delete: "Sil",
  "Disconnect it first": "Önce bağlantıyı kesin",
  "Delete profile": "Profili sil",
  "Delete {name}": "{name} profilini sil",
  Name: "Ad",
  WARP: "WARP",
  Proxy: "Proxy",
  "Through Cloudflare WARP": "Cloudflare WARP üzerinden",
  "Through Netwend's proxy": "Netwend'in proxy'si üzerinden",
  "WARP is not installed": "WARP yüklü değil",
  "Choose at least one app": "En az bir uygulama seçin",
  "{count} app chosen": "{count} uygulama seçildi",
  "{count} apps chosen": "{count} uygulama seçildi",
  "Create profile": "Profil oluştur",
  "Apps in {name}": "{name} içindeki uygulamalar",
  "A running profile uses the new list the next time it opens its apps.":
    "Çalışan bir profil, uygulamalarını bir sonraki açışında yeni listeyi kullanır.",
  Save: "Kaydet",
};
