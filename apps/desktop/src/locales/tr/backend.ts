/**
 * Turkish for the short messages and states the Rust side sends. A key with
 * `{name}` stands for a message with a name or a path in it; see `NAMED` in
 * i18n.ts. What the system itself says, and rarer errors, are shown as they
 * come.
 */
export const backend: Record<string, string> = {
  // What the backend says
  "No answer in time": "Zamanında yanıt gelmedi",
  "Connection was cut": "Bağlantı kesildi",
  "Disconnected": "Bağlı değil",
  "Enter your proxy's server first": "Önce proxy'nizin sunucusunu girin",
  "Paste your WireGuard configuration first": "Önce WireGuard yapılandırmanızı yapıştırın",
  "Fast, logs kept for 24 hours": "Hızlı, kayıtlar 24 saat tutulur",
  "Widely used": "Yaygın olarak kullanılır",
  "Blocks known malicious domains": "Bilinen zararlı alan adlarını engeller",
  "Blocks ads and trackers": "Reklamları ve izleyicileri engeller",
  "Fast nearly everywhere; keeps no logs that identify you.": "Neredeyse her yerde hızlı; sizi tanımlayan kayıt tutmaz.",
  "Widely reachable; Google keeps short-lived logs.": "Hemen her yerden erişilebilir; Google kısa süreli kayıt tutar.",
  "Blocks known malware domains; a Swiss nonprofit.":
    "Bilinen kötü amaçlı yazılım alan adlarını engeller; İsviçreli, kâr amacı gütmeyen bir kuruluş.",
  "Blocks ads and trackers for every app.": "Tüm uygulamalar için reklamları ve izleyicileri engeller.",
  "Canceled": "İptal edildi",
  "Choose at least one app": "En az bir uygulama seçin",
  "This app isn't one of the chosen apps": "Bu uygulama seçili uygulamalardan biri değil",
  "Not installed": "Kurulu değil",
  "it didn't quit": "Uygulama kapanmadı",
  "macOS hasn't finished closing it. Try again in a moment":
    "macOS uygulamayı kapatmayı henüz bitirmedi. Birazdan yeniden deneyin",
  "This network has no router with a page of its own": "Bu ağda kendi arayüzü olan bir modem yok",
  "The router doesn't answer with a page": "Modem bir arayüzle yanıt vermiyor",
  "This build of Netwend has no Netwend Tunnel": "Netwend'in bu sürümünde Netwend Tüneli yok",
  "Start a profile first": "Önce bir profil başlatın",
  "{name} isn't an app Netwend found on this computer": "{name}, Netwend'in bu bilgisayarda bulduğu bir uygulama değil",
  "A profile named {name} already exists": "{name} adında bir profil zaten var",
  "Name not found": "Ad bulunamadı",
  "Couldn't connect": "Bağlanılamadı",
  "The server that answered isn't this site; DNS may send its name elsewhere":
    "Yanıt veren sunucu bu site değil; DNS bu adı başka bir yere yönlendiriyor olabilir",
  "No reply": "Yanıt yok",
  "Its name doesn't resolve on this network": "Adı bu ağda çözümlenmiyor",
  "The connection was refused": "Bağlantı reddedildi",
  "The connection was cut": "Bağlantı kesildi",
  "It couldn't be reached": "Ulaşılamadı",
  "the test stopped": "test durdu",
  "Netwend still has settings to put back. Stop the route again first":
    "Netwend'in eski haline getirmesi gereken ayarlar hâlâ var. Önce rotayı yeniden durdurun",
  "Restore your DNS servers first, so Netwend can put them back": "Önce DNS sunucularınızı geri yükleyin ki Netwend onları eski haline getirebilsin",
  "The profile is running, but nothing listens for its apps": "Profil çalışıyor ama uygulamaları için dinleyen bir şey yok",
  "Netwend's record of the DNS servers from before couldn't be read, so they can't be put back: Set them yourself, or choose Automatic":
    "Netwend'in önceki DNS sunucularına ilişkin kaydı okunamadı, bu yüzden sunucular eski haline getirilemiyor: Onları kendiniz ayarlayın ya da Otomatik'i seçin",
  "Netwend's record of how WARP was set before couldn't be read. WARP is disconnected; its mode stays as it is, so check it in the WARP app":
    "Netwend'in WARP'ın önceki ayarına ilişkin kaydı okunamadı. WARP'ın bağlantısı kesildi; modu olduğu gibi kaldı, bu yüzden WARP uygulamasından kontrol edin",
  "Netwend's record of this computer's proxy settings couldn't be read, so what they were before can't be put back. The proxies that pointed at Netwend Tunnel are off; check the rest in the system's proxy settings":
    "Netwend'in bu bilgisayarın proxy ayarlarına ilişkin kaydı okunamadı, bu yüzden ayarlar eski haline getirilemiyor. Netwend Tüneli'ne yönlendirilen proxy'ler kapatıldı; gerisini sistemin proxy ayarlarından kontrol edin",
  // What a start, a stop, or a change of settings can end with
  "Canceled; nothing was changed": "İptal edildi, hiçbir şey değişmedi",
  "Canceled; nothing was cleared": "İptal edildi, hiçbir şey temizlenmedi",
  "Canceled; the profile is still installed": "İptal edildi, profil hâlâ yüklü",
  "Canceled; the proxy settings were not changed": "İptal edildi, proxy ayarları değişmedi",
  "{name} isn't connected, so its DNS servers weren't put back. Connect it, then choose \"Restore\" again":
    "{name} bağlı olmadığı için DNS sunucuları geri yüklenemedi. Bağlayın, sonra yeniden \"Geri yükle\" düğmesine basın",
  "{name} isn't connected and still has the DNS servers that Netwend set. Connect it, then choose \"Restore\" on the \"DNS\" screen first":
    "{name} bağlı değil ve Netwend'in ayarladığı DNS sunucuları onda hâlâ duruyor. Önce bağlayın, sonra \"DNS\" ekranında \"Geri yükle\" düğmesine basın",
  "The DNS servers {name} were for one network only, so Netwend didn't set them for every network. If that network doesn't use them again, enter them in Windows Settings":
    "{name} DNS sunucuları yalnızca tek bir ağ içindi, bu yüzden Netwend onları bütün ağlar için ayarlamadı. O ağ bu sunucuları yeniden kullanmıyorsa onları Windows Ayarları'nda girin",
  "Windows set the DNS servers but didn't turn on HTTPS for them, so your network can still read and change the answers":
    "Windows DNS sunucularını ayarladı ama onlar için HTTPS'i açmadı, bu yüzden ağınız yanıtları hâlâ okuyabilir ve değiştirebilir",
  "Windows put the DNS servers back but still asks the ones Netwend set over HTTPS wherever they're used":
    "Windows DNS sunucularını eski haline getirdi ama Netwend'in ayarladığı sunuculara, kullanıldıkları her yerde hâlâ HTTPS üzerinden soruyor",
  "the DNS servers of {name} didn't change": "DNS sunucuları değişmedi: {name}",
  "the proxy settings of {name} didn't change": "Proxy ayarları değişmedi: {name}",
  "this computer's proxy settings didn't change": "Bu bilgisayarın proxy ayarları değişmedi",
  "can't read this computer's proxy settings": "Bu bilgisayarın proxy ayarları okunamıyor",
  "can't read this computer's DNS servers": "Bu bilgisayarın DNS sunucuları okunamıyor",
  "no network connection reaches the internet": "İnternete ulaşan bir ağ bağlantısı yok",
  "Windows didn't accept the change": "Windows değişikliği kabul etmedi",
  "{name} uses an automatic proxy configuration, which comes before Netwend's proxy. Turn it off in System Settings, under Network, to use this route":
    "{name} otomatik proxy yapılandırması kullanıyor ve bu yapılandırma Netwend'in proxy'sinden önce geliyor. Bu rotayı kullanmak için onu Sistem Ayarları'nın Ağ bölümünde kapatın",
  "{name} uses a proxy with a username and password, which Netwend couldn't put back as it was. To use this route, turn that proxy off in System Settings, under Network; you may have to enter its password again later":
    "{name} kullanıcı adı ve parola isteyen bir proxy kullanıyor ve Netwend bunu eski haline getiremez. Bu rotayı kullanmak için o proxy'yi Sistem Ayarları'nın Ağ bölümünde kapatın; parolasını sonra yeniden girmeniz gerekebilir",
  "this computer uses a proxy setup script, which comes before Netwend's proxy. Turn it off in Windows Settings, under Network & internet, Proxy, to use this route":
    "Bu bilgisayar bir proxy kurulum betiği kullanıyor ve bu betik Netwend'in proxy'sinden önce geliyor. Bu rotayı kullanmak için onu Windows Ayarları'nda, Ağ ve internet altındaki Proxy bölümünde kapatın",
  "changing the proxy settings failed: {name}": "Proxy ayarları değiştirilemedi: {name}",
  "changing DNS failed: {name}": "DNS değiştirilemedi: {name}",
  "clearing caches failed: {name}": "Önbellekler temizlenemedi: {name}",
  "removing the profile failed: {name}": "Profil kaldırılamadı: {name}",
  "can't run PowerShell: {name}": "PowerShell çalıştırılamıyor: {name}",
  "can't open Netwend Tunnel's local proxy: {name}": "Netwend Tüneli'nin yerel proxy'si açılamıyor: {name}",
  "can't reach the proxy at {name}": "Proxy'ye ulaşılamıyor: {name}",
  "Your proxy didn't answer: {name}": "Proxy'niz yanıt vermedi: {name}",
  "Your WireGuard server didn't answer: {name}": "WireGuard sunucunuz yanıt vermedi: {name}",
  "Netwend Tunnel couldn't reach Cloudflare: {name}": "Netwend Tüneli Cloudflare'e ulaşamadı: {name}",
  "The WARP registration failed: {name}": "WARP kaydı başarısız oldu: {name}",
  "Cloudflare didn't answer the registration in time": "Cloudflare kayıt isteğine zamanında yanıt vermedi",
  "Tor didn't connect. Your network may block it": "Tor bağlanamadı. Ağınız onu engelliyor olabilir",
  "Tor didn't start": "Tor başlamadı",
  "Tor didn't stop": "Tor durmadı",
  "wireproxy didn't stop": "wireproxy durmadı",
  "Netwend Tunnel didn't start": "Netwend Tüneli başlamadı",
  "Netwend Tunnel didn't stop": "Netwend Tüneli durmadı",
  "This build of Netwend has no Tor": "Netwend'in bu sürümünde Tor yok",
  "This build of Netwend can't connect to WireGuard": "Netwend'in bu sürümü WireGuard'a bağlanamıyor",
  "Add your WireGuard configuration first: Settings, Netwend Tunnel, WireGuard":
    "Önce WireGuard yapılandırmanızı ekleyin: Ayarlar, Netwend Tüneli, WireGuard",
  "no answer in time": "zamanında yanıt gelmedi",
  "can't reach 1.1.1.1": "1.1.1.1 adresine ulaşılamıyor",
  "the proxy closed the connection": "proxy bağlantıyı kapattı",
  "the proxy doesn't speak SOCKS5": "proxy SOCKS5 kullanmıyor",
  "the proxy refused the username or password": "proxy kullanıcı adını veya parolayı kabul etmedi",
  "the proxy wants a username and password": "proxy kullanıcı adı ve parola istiyor",
  "The record is kept as {path}": "Kayıt şu adla saklandı: {path}",
};
