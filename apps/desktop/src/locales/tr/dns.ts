/** Turkish for DNS, keyed by the English text and grouped by the file that says it first. */
export const dns: Record<string, string> = {
  // dns.ts
  "WARP's resolver": "WARP'ın çözümleyicisi",
  "This computer's resolver": "Bu bilgisayarın çözümleyicisi",
  "No such name": "Böyle bir ad yok",
  "No IPv4 address": "IPv4 adresi yok",
  "DNS comparison": "DNS karşılaştırması",
  "{resolver} ({address}): no answer": "{resolver} ({address}): yanıt yok",
  "{resolver} ({address}): median {median}, answered {answered} of {asked}":
    "{resolver} ({address}): medyan {median}, {asked} sorgudan {answered} tanesi yanıtlandı",

  // screens/Dns.tsx
  "Comparison": "Karşılaştırma",
  "Comparing": "Karşılaştırılıyor",
  "Compare again": "Yeniden karşılaştır",
  "{resolver} sends {name} to {addresses}, an address none of the public resolvers give. That can mean the name is filtered on your network.":
    "{resolver}, {name} adını {addresses} adresine yönlendiriyor; genel çözümleyicilerin hiçbiri bu adresi vermiyor. Bu, adın ağınızda filtrelendiği anlamına gelebilir.",
  "Resolver": "Çözümleyici",
  "Address": "Adres",
  "Median answer time": "Medyan yanıt süresi",
  "Median": "Medyan",
  "Answered": "Yanıtlanan",
  "Each resolver is asked directly, over plain DNS on UDP port 53, for the same five names; the expandable rows show each one. Popular names usually come from the resolver's cache, which is what browsing sees too. A local resolver such as WARP's answers from this computer, so it's always fastest. A different DNS server gets around filtering that works through DNS only; blocks that inspect traffic itself aren't affected by it.":
    "Her çözümleyiciye aynı beş ad, UDP 53 numaralı bağlantı noktasından düz DNS ile doğrudan sorulur; açılan satırlar her birini gösterir. Popüler adlar genellikle çözümleyicinin önbelleğinden gelir; tarayıcı da aynısını görür. WARP'ınki gibi yerel bir çözümleyici bu bilgisayardan yanıt verir, bu yüzden her zaman en hızlısıdır. Farklı bir DNS sunucusu yalnızca DNS üzerinden çalışan filtrelemeyi aşar; trafiğin kendisini inceleyen engellemeler bundan etkilenmez.",
  "Fastest public": "En hızlı genel",
  "In use": "Kullanımda",
  "none": "yok",
  "Copy addresses": "Adresleri kopyala",
  "from your network": "ağdan otomatik",
  "Changing DNS servers is only supported on macOS and Windows so far. The comparison below works everywhere.":
    "DNS sunucularını değiştirmek şimdilik yalnızca macOS ve Windows'ta destekleniyor. Aşağıdaki karşılaştırma her yerde çalışır.",
  "Automatic": "Otomatik",
  "Network's own": "Ağın kendi sunucuları",
  "Custom": "Özel",
  "Any address": "Herhangi bir adres",
  "DNS servers for {service}": "{service} için DNS sunucuları",
  "DNS servers": "DNS sunucuları",
  "In use: {servers}": "Kullanımda: {servers}",
  "Up to four addresses, such as 1.1.1.1, 9.9.9.9": "En fazla dört adres, örneğin 1.1.1.1, 9.9.9.9",
  "Custom DNS servers": "Özel DNS sunucuları",
  "WARP is on and answers DNS itself, so these servers take effect once WARP is off.":
    "WARP açık ve DNS'i kendisi yanıtlıyor; bu sunucular WARP kapatılınca geçerli olur.",
  "Encrypted over HTTPS": "HTTPS üzerinden şifreli",
  "Not encrypted, so your network can read and change the answers.":
    "Şifreli değil; ağınız yanıtları okuyabilir ve değiştirebilir.",
  "Turn on encryption": "Şifrelemeyi aç",
  "Not encrypted, so your network can read and change the answers. Turning that on needs Windows 11 and no policy against it.":
    "Şifreli değil; ağınız yanıtları okuyabilir ve değiştirebilir. Şifrelemeyi açmak için Windows 11 gerekir ve bir ilkenin bunu engellememesi gerekir.",
  "Encrypted DNS is on through {provider} and answers instead of these servers. Turn it off below to use them.":
    "Şifreli DNS {provider} ile açık ve bu sunucuların yerine yanıt veriyor. Bu sunucuları kullanmak için onu aşağıdan kapatın.",
  "Use automatic": "Otomatiği kullan",
  "Use these servers": "Bu sunucuları kullan",
  "Windows keeps IPv4 and IPv6 servers apart, so it also asks {servers} from your network. To replace that too, choose a service above, or enter both IPv4 and IPv6 addresses.":
    "Windows, IPv4 ve IPv6 sunucularını ayrı tutar, bu yüzden ağınızın verdiği {servers} sunucusuna da soruyor. Onu da değiştirmek için yukarıdan bir hizmet seçin ya da hem IPv4 hem IPv6 adresi girin.",
  "The system may ask for your permission or password.": "Sistem onayınızı ya da parolanızı isteyebilir.",
  "DNS cache cleared": "DNS önbelleği temizlendi",
  "Names this computer already looked up stay cached.": "Bu bilgisayarın daha önce sorguladığı adlar önbellekte kalır.",
  "Clearing...": "Temizleniyor...",
  "Clear the DNS cache": "DNS önbelleğini temizle",
  "Restore {servers}": "Geri yükle: {servers}",
  "Netwend changed the DNS servers of {service}. Restore puts back what was there before, even after a restart.":
    "Netwend, {service} bağlantısının DNS sunucularını değiştirdi. Geri yükle, yeniden başlatmadan sonra bile önceki ayarları geri getirir.",

  // components/FirstDnsDialog.tsx
  "Change your DNS servers?": "DNS sunucularınız değiştirilsin mi?",
  "DNS servers turn the names of sites into addresses. Some networks filter names through their own.":
    "DNS sunucuları, site adlarını adreslere çevirir. Bazı ağlar adları kendi sunucuları üzerinden filtreler.",
  "You choose the servers on the DNS screen, normally or over HTTPS. Nothing changes before that, and you can go back there at any time.":
    "Sunucuları DNS ekranında, normal ya da HTTPS üzerinden seçersiniz. Siz seçmeden hiçbir şey değişmez, istediğinizde oradan geri dönebilirsiniz.",
  "Keep them": "Değiştirme",
  "Choose servers": "Sunucu seç",

  // components/EncryptDnsDialog.tsx
  "Use these servers normally or over HTTPS?": "DNS normal mi, HTTPS üzerinden mi çalışsın?",
  "Over HTTPS, your network can't see which names this computer looks up, or change the answers.":
    "HTTPS üzerinden çalışırsa ağınız, bu bilgisayarın hangi adları sorguladığını göremez ve yanıtları değiştiremez.",
  "For HTTPS, System Settings opens, and you install a profile there.":
    "HTTPS için Sistem Ayarları açılır ve orada bir profil yüklersiniz.",
  "If HTTPS is blocked on your network, Windows goes back to asking without encryption.":
    "HTTPS ağınızda engelliyse Windows yeniden şifrelemeden sorar.",
  "Normal": "Normal",
  "Over HTTPS": "HTTPS üzerinden",

  // screens/dns/ClearCaches.tsx
  "DNS cache": "DNS önbelleği",
  "Local network cache": "Yerel ağ önbelleği",
  "Names already looked up. Clear it after changing DNS servers, or when a site still goes to an old address.":
    "Daha önce sorgulanan adlar. DNS sunucularını değiştirdikten sonra ya da bir site hâlâ eski bir adrese gidiyorsa temizleyin.",
  "Addresses of devices on your network, such as the router (ARP). Clear it after changing routers or networks. Connections may pause for a moment.":
    "Ağınızdaki cihazların, örneğin yönlendiricinin adresleri (ARP). Yönlendirici ya da ağ değiştirdikten sonra temizleyin. Bağlantılar bir anlığına duraklayabilir.",
  "Caches fill again on their own, so there's nothing to undo. macOS asks for your password.":
    "Önbellekler kendiliğinden yeniden dolar, bu yüzden geri alınacak bir şey yoktur. macOS parolanızı ister.",
  "This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. macOS asks for your administrator password first.":
    "Bu işlem ayarlarınızda hiçbir şeyi değiştirmez; yalnızca sistemin zaman kazanmak için tuttuğu listeleri boşaltır ve bu listeler kendiliğinden yeniden dolar. macOS önce yönetici parolanızı ister.",
  "Caches fill again on their own, so there's nothing to undo. Windows may ask to allow the change.":
    "Önbellekler kendiliğinden yeniden dolar, bu yüzden geri alınacak bir şey yoktur. Windows değişikliğe izin vermenizi isteyebilir.",
  "This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. Windows may ask to allow the change first.":
    "Bu işlem ayarlarınızda hiçbir şeyi değiştirmez; yalnızca sistemin zaman kazanmak için tuttuğu listeleri boşaltır ve bu listeler kendiliğinden yeniden dolar. Windows önce değişikliğe izin vermenizi isteyebilir.",
  "Caches fill again on their own, so there's nothing to undo. The system may ask for your password.":
    "Önbellekler kendiliğinden yeniden dolar, bu yüzden geri alınacak bir şey yoktur. Sistem parolanızı isteyebilir.",
  "This changes nothing in your settings: It only empties lists the system keeps to save time, and they fill again on their own. The system may ask for your administrator password first.":
    "Bu işlem ayarlarınızda hiçbir şeyi değiştirmez: Yalnızca sistemin zaman kazanmak için tuttuğu listeleri boşaltır ve bu listeler kendiliğinden yeniden dolar. Sistem önce yönetici parolanızı isteyebilir.",
  "Netwend runs dscacheutil -flushcache and restarts mDNSResponder, the part of macOS that looks up names. Every name this computer has looked up is forgotten.":
    "Netwend, dscacheutil -flushcache komutunu çalıştırır ve macOS'ta alan adlarını çözen mDNSResponder hizmetini yeniden başlatır. Bu bilgisayarın daha önce çözdüğü tüm alan adları unutulur.",
  "Netwend runs ipconfig /flushdns. Every name this computer has looked up is forgotten.":
    "Netwend, ipconfig /flushdns komutunu çalıştırır. Bu bilgisayarın daha önce çözdüğü tüm alan adları unutulur.",
  "Netwend asks the system's resolver to empty its cache. Every name this computer has looked up is forgotten.":
    "Netwend, sistemin çözümleyicisinden önbelleğini boşaltmasını ister. Bu bilgisayarın daha önce sorguladığı tüm adlar unutulur.",
  "Netwend runs arp -a -d, which deletes every entry in the table that links addresses on your network to devices, the router included.":
    "Netwend, arp -a -d komutunu çalıştırır. Bu komut, ağınızdaki adresleri cihazlarla eşleştiren tablodaki tüm kayıtları, yönlendirici dahil, siler.",
  "Netwend runs netsh interface ip delete arpcache, which deletes every entry in the table that links addresses on your network to devices, the router included.":
    "Netwend, netsh interface ip delete arpcache komutunu çalıştırır. Bu komut, ağınızdaki adresleri cihazlarla eşleştiren tablodaki tüm kayıtları, yönlendirici dahil, siler.",
  "Netwend deletes every entry in the table that links addresses on your network to devices, the router included.":
    "Netwend, ağınızdaki adresleri cihazlarla eşleştiren tablodaki tüm kayıtları, yönlendirici dahil, siler.",
  "The next visit to each site asks the DNS server again, so the first page or app connection can take a few milliseconds to a second longer.":
    "Her siteye bir sonraki girişte DNS sunucusuna yeniden sorulur; bu yüzden ilk sayfa ya da uygulama bağlantısı birkaç milisaniye ile bir saniye kadar daha uzun sürebilir.",
  "Sites that moved to a new address are found at the new one.": "Adresi değişen siteler yeni adreslerinde bulunur.",
  "Connections already open, such as a call or a download, carry on.": "Görüşme ya da indirme gibi açık bağlantılar kesilmeden devam eder.",
  "This computer asks again which device has each address; for a moment, usually under a second, traffic may pause.":
    "Bilgisayar, hangi adresin hangi cihaza ait olduğunu yeniden sorar; bu sırada trafik kısa bir süre, genellikle bir saniyeden az, duraklayabilir.",
  "A game, call, or stream may stutter briefly; downloads carry on.": "Oyun, görüşme ya da yayın kısa bir an takılabilir; indirmeler devam eder.",
  "Useful after changing routers or networks, or when a device on your network can't be reached.":
    "Yönlendirici ya da ağ değiştirdikten sonra veya ağınızdaki bir cihaza ulaşılamadığında işe yarar.",
  "Network caches": "Ağ önbellekleri",
  "Cleared {time}": "Temizlendi ({time})",
  "Clearing": "Temizleniyor",
  "Clear caches": "Önbellekleri temizle",
  "Clear this network cache?": "Bu ağ önbelleği temizlensin mi?",
  "Clear these network caches?": "Bu ağ önbellekleri temizlensin mi?",
  "What happens next": "Sonrasında ne olur",
  "Nothing is deleted from your files, browsers, or apps, and no setting needs putting back.":
    "Dosyalarınızdan, tarayıcılarınızdan ya da uygulamalarınızdan hiçbir şey silinmez ve geri alınması gereken bir ayar yoktur.",

  // screens/dns/BrowserCookies.tsx
  "Browser cookies": "Tarayıcı çerezleri",
  "macOS couldn't open it": "macOS açamadı",
  "Open browser": "Aç",
  "Opens its page for deleting browsing data, where you choose cookies. If another page opens, look under privacy in its settings.":
    "Tarama verilerini silme sayfasını açar, çerezleri orada seçersiniz. Başka bir sayfa açılırsa ayarlarındaki gizlilik bölümüne bakın.",
  "Opens the browser. Cookies are under privacy in its settings.": "Tarayıcıyı açar. Çerezler, ayarlarındaki gizlilik bölümündedir.",
  "In Safari, open Settings, then Privacy, and remove the website data there.":
    "Safari'de Ayarlar'ı, ardından Gizlilik bölümünü açın ve web sitesi verilerini oradan silin.",
  "Netwend deletes no cookies itself: You do that in the browser, for each of its profiles. Most sites then ask you to sign in again.":
    "Netwend çerezleri kendisi silmez: Bunu tarayıcıda, her profil için ayrı ayrı siz yaparsınız. Ardından sitelerin çoğu yeniden giriş yapmanızı ister.",

  // screens/dns/EncryptedDns.tsx
  "Testing": "Test ediliyor",
  "Test again": "Yeniden test et",
  "Encrypted DNS": "Şifreli DNS",
  "On. This computer's lookups go to {provider} over HTTPS, where the network can't read or change them.":
    "Açık. Bu bilgisayarın sorguları HTTPS üzerinden {provider} ile çözülüyor; ağ bunları okuyamaz ya da değiştiremez.",
  "the chosen provider": "seçilen sağlayıcı",
  "{provider} doesn't answer over HTTPS on this network, so encryption wasn't turned on.":
    "{provider} bu ağda HTTPS üzerinden yanıt vermiyor, bu yüzden şifreleme açılmadı.",
  "Netwend can't turn this on here. The times below still show which providers this network lets through.":
    "Netwend bunu burada açamaz. Aşağıdaki süreler yine de bu ağın hangi sağlayıcılara izin verdiğini gösterir.",
  "Off. Lookups travel unencrypted, so the network can read them and answer for them.":
    "Kapalı. Sorgular şifrelenmeden gider; ağ bunları okuyabilir ve onların yerine yanıt verebilir.",
  "Turn off": "Kapat",
  "One step left in System Settings.": "Sistem Ayarları'nda bir adım kaldı.",
  "Open General, then Device Management, double-click the Netwend profile, and choose Install. Netwend notices when it's done.":
    "Genel'i, ardından Aygıt Yönetimi'ni açın, Netwend profiline çift tıklayın ve Yükle'yi seçin. İşlem bitince Netwend bunu fark eder.",
  "Fastest here": "Burada en hızlı",
  "Unreachable": "Ulaşılamıyor",
  "Use": "Kullan",
  "Each provider is asked for {name} over HTTPS; the time includes setting up the secure connection, which happens once and is then reused. A provider marked unreachable is likely blocked on this network.":
    "Her sağlayıcıya HTTPS üzerinden {name} sorulur; süre, bir kez kurulup sonra yeniden kullanılan güvenli bağlantının kurulumunu da içerir. Ulaşılamıyor olarak işaretlenen bir sağlayıcı büyük olasılıkla bu ağda engellenmiştir.",
  "While WARP is connected it answers lookups itself, already encrypted; the profile matters when WARP is off.":
    "WARP bağlıyken sorguları zaten şifreli olarak kendisi yanıtlar; profil, WARP kapalıyken önem taşır.",
};
