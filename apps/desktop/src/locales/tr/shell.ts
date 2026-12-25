/** Turkish for the shell screens, keyed by the English text. */
export const shell: Record<string, string> = {
  About: "Hakkında",
  Version: "Sürüm",
  "Update": "Güncelle",
  "Update to v{version}": "Güncelle: v{version}",
  "Look for new versions": "Yeni sürümleri kontrol et",
  "Asks GitHub when Netwend opens and every six hours. Nothing about you or this computer is sent.":
    "Netwend açılırken ve altı saatte bir GitHub'a sorar. Sizinle ya da bu bilgisayarla ilgili hiçbir şey gönderilmez.",
  "Netwend v{version} is out": "Netwend v{version} çıktı",
  "It can be installed from here, without downloading Netwend again.": "Netwend'i yeniden indirmeden buradan kurabilirsiniz.",
  "Update Netwend to v{version}?": "Netwend v{version} sürümüne güncellensin mi?",
  "Netwend downloads the new version, closes, and opens again. Your settings and profiles stay.":
    "Netwend yeni sürümü indirir, kapanır ve yeniden açılır. Ayarlarınız ve profilleriniz kalır.",
  "The route that is on now is turned off, so connect again afterwards.": "Şu an açık olan rota kapatılır; sonrasında yeniden bağlanın.",
  "{apps} closes and opens again without Netwend, so save your work there first.":
    "{apps} kapanıp Netwend olmadan yeniden açılır; önce oradaki işinizi kaydedin.",
  "What's new": "Yenilikler",
  "Later": "Daha sonra",
  "Update and reopen": "Güncelle ve yeniden aç",
  "Downloading...": "İndiriliyor...",
  "Downloading... {percent}%": "İndiriliyor... %{percent}",
  "Installing...": "Kuruluyor...",
  "The update didn't install": "Güncelleme kurulamadı",
  "You can still download it from its page on GitHub.": "Yine de GitHub'daki sayfasından indirebilirsiniz.",
  "Open its page": "Sayfasını aç",
  "Try again": "Yeniden dene",
  "Checking GitHub for the latest version...": "En son sürüm GitHub'da kontrol ediliyor...",
  "Installed: v{current}. Latest version unknown.": "Yüklü: v{current}. En son sürüm bilinmiyor.",
  "Installed: v{current}. A new version is out: v{latest}.": "Yüklü: v{current}. Yeni sürüm var: v{latest}.",
  "Installed: v{current}. This is the latest version.": "Yüklü: v{current}. En son sürümü kullanıyorsunuz.",
  "Made by": "Yapımcı",
  // Sections
  "Overview": "Genel Bakış",
  "Monitor": "İzleme",
  "Network": "Ağ",
  "Route": "Rota",
  "DNS": "DNS",
  "Profiles": "Profiller",
  "Diagnostics": "Tanılama",
  "Settings": "Ayarlar",
  "Sections": "Bölümler",
  "(measuring)": "(ölçülüyor)",

  // App
  "Settings weren't saved": "Ayarlar kaydedilemedi",
  "The connection check didn't run": "Bağlantı kontrolü çalışmadı",
  "The apps didn't open": "Uygulamalar açılamadı",
  "That didn't work": "İşlem başarısız oldu",
  "Disconnecting": "Bağlantı kesiliyor",
  "Netwend can't read its settings": "Netwend ayarlarını okuyamıyor",
  "Fix the config file, then check again. Nothing on your system was changed.":
    "Yapılandırma dosyasını düzeltip yeniden kontrol edin. Sisteminizde hiçbir şey değiştirilmedi.",
  "Check again": "Yeniden kontrol et",
  "Loading": "Yükleniyor",

  // Status
  "Direct": "Doğrudan",
  "Netwend proxy": "Netwend proxy",
  "Netwend is off": "Netwend kapalı",
  "WARP is active for {apps}": "WARP etkin: {apps}",
  "WARP is active": "WARP etkin",
  "Proxy is active for {apps}": "Proxy etkin: {apps}",
  "Proxy is active": "Proxy etkin",
  "Connecting": "Bağlanıyor",
  "This takes a few seconds.": "Bu birkaç saniye sürer.",
  "Checking": "Kontrol ediliyor",
  "Asking the wider internet and Discord.": "Genel internete ve Discord'a soruluyor.",
  "Interrupted": "Kesildi",
  "Connect again": "Yeniden bağlan",
  "WARP isn't connected": "WARP bağlı değil",
  'WARP reports "{status}". Open the WARP app, or connect again.':
    'WARP durumu: "{status}". WARP uygulamasını açın ya da yeniden bağlanın.',
  "Offline": "Çevrimdışı",
  "No connection": "Bağlantı yok",
  "Neither the wider internet nor Discord answered. Check your network.":
    "Ne genel internet ne de Discord yanıt verdi. Ağınızı kontrol edin.",
  "Every app connects directly.": "Tüm uygulamalar doğrudan bağlanıyor.",
  "Every app connects directly, and Discord doesn't answer that way. Choose Discord below and connect.":
    "Tüm uygulamalar doğrudan bağlanıyor ve Discord bu yolla yanıt vermiyor. Aşağıdan Discord'u seçip bağlanın.",
  "Connected": "Bağlı",
  "Only these apps take the route. Everything else connects directly.":
    "Bu rotayı yalnızca bu uygulamalar kullanıyor. Geri kalan her şey doğrudan bağlanıyor.",
  "All of this computer's traffic goes through WARP.": "Bu bilgisayarın tüm trafiği WARP üzerinden geçiyor.",
  "Apps set to Netwend's proxy go through it.": "Netwend proxy'sini kullanacak şekilde ayarlanan uygulamalar onun üzerinden geçiyor.",
  "Blocked": "Engellendi",
  "The internet works, but Discord doesn't answer through WARP.": "İnternet çalışıyor, ancak Discord WARP üzerinden yanıt vermiyor.",
  "The internet works, but Discord doesn't answer through the proxy. Try WARP.":
    "İnternet çalışıyor, ancak Discord proxy üzerinden yanıt vermiyor. WARP'ı deneyin.",

  // Profile descriptions
  "Off": "Kapalı",
  "WARP, whole computer": "WARP, tüm bilgisayar",
  "Proxy": "Proxy",
  "WARP, chosen apps": "WARP, seçili uygulamalar",
  "Proxy, chosen apps": "Proxy, seçili uygulamalar",
  "Global": "Genel",
  "Per app": "Uygulama bazlı",
  "Rules": "Kurallar",
  "{first} and {second}": "{first} ve {second}",
  "{first}, {second}, and {count} more": "{first}, {second} ve {count} tane daha",
  "Needs Cloudflare WARP. Install it from 1.1.1.1, open it once, and finish its setup.":
    "Cloudflare WARP gerekli. 1.1.1.1 adresinden yükleyin, bir kez açıp kurulumunu tamamlayın.",
  "Every app connects directly. Netwend changes nothing.": "Tüm uygulamalar doğrudan bağlanır. Netwend hiçbir şeyi değiştirmez.",
  "All of this computer's traffic goes through WARP, voice and video included. Turning off puts your WARP settings back.":
    "Bu bilgisayarın sesli ve görüntülü görüşmeler dahil tüm trafiği WARP üzerinden geçer. Kapattığınızda WARP ayarlarınız eski haline döner.",
  "Apps you point at Netwend's proxy go through it. Everything else, voice included, connects directly.":
    "Netwend proxy'sine yönlendirdiğiniz uygulamalar onun üzerinden geçer. Ses dahil geri kalan her şey doğrudan bağlanır.",
  "Netwend opens {apps} through Netwend Tunnel, which uses Cloudflare's WARP network. Everything else, voice included, connects directly.":
    "Netwend şunları Cloudflare'in WARP ağını kullanan Netwend Tüneli üzerinden açar: {apps}. Ses dahil geri kalan her şey doğrudan bağlanır.",
  "Netwend opens {apps} through WARP. Everything else, voice included, connects directly.":
    "Netwend şunları WARP üzerinden açar: {apps}. Ses dahil geri kalan her şey doğrudan bağlanır.",
  "Netwend opens {apps} through its proxy. Everything else, voice included, connects directly.":
    "Netwend şunları kendi proxy'si üzerinden açar: {apps}. Ses dahil geri kalan her şey doğrudan bağlanır.",
  "Not available yet.": "Henüz kullanılamıyor.",

  // Shared controls
  "Copied": "Kopyalandı",
  "Copy": "Kopyala",
  "Close": "Kapat",
  "Search apps": "Uygulama ara",
  "Looking for apps": "Uygulamalar aranıyor",
  "No app matches.": "Eşleşen uygulama yok.",
  "Works with Netwend": "Netwend ile çalışır",
  "May ignore the route": "Rotayı yok sayabilir",

  // Overview
  "Opening {apps}": "Açılıyor: {apps}",
  "Connecting to WARP": "WARP'a bağlanılıyor",
  "Disconnect": "Bağlantıyı kes",
  "Connect": "Bağlan",
  "Open apps": "Uygulamaları aç",
  "Reachable": "Erişilebilir",
  "No answer": "Yanıt yok",
  "Response": "Yanıt süresi",
  "WARP": "WARP",
  "Apps": "Uygulamalar",
  "Netwend stays out of the way. Every app connects as it normally would.":
    "Netwend devreye girmez. Tüm uygulamalar her zamanki gibi bağlanır.",
  "(on now)": "(şu an açık)",
  "More about this route": "Bu rota hakkında daha fazla bilgi",
  "local proxy": "yerel proxy",
  "whole computer": "tüm bilgisayar",
  "This computer": "Bu bilgisayar",
  "Connection path": "Bağlantı yolu",
  "Path": "Yol",
  "Discord": "Discord",
  "Internet": "İnternet",
  "Asking the wider internet.": "İnternete soruluyor.",
  "The wider internet didn't answer. Check your network.": "İnternet yanıt vermedi. Ağınızı kontrol edin.",
  "WARP proxy": "WARP proxy",
  "Not installed": "Yüklü değil",
  "Listening": "Dinliyor",
  "Connectivity": "Bağlantı durumu",
  "just now": "az önce",
  "{count}s ago": "{count} sn önce",
  "{count}m ago": "{count} dk önce",

  // Settings
  "How Netwend looks, where Netwend Tunnel goes out, and how it starts and closes.":
    "Netwend'in görünümü, Netwend Tüneli'nin nereden çıktığı, açılışı ve kapanışı.",
  "Appearance": "Görünüm",
  "Language": "Dil",
  "System uses Turkish when your computer is in Turkish, and English otherwise.":
    "Sistem seçeneği, bilgisayarınız Türkçe ise Türkçe, değilse İngilizce kullanır.",
  "System": "Sistem",
  "Theme": "Tema",
  "System follows your computer's light or dark setting as it changes.":
    "Sistem seçeneği, bilgisayarınızın açık veya koyu ayarını değiştikçe izler.",
  "Light": "Açık",
  "Dark": "Koyu",
  "Texture": "Doku",
  "A fine grain, like a matte surface.": "Mat bir yüzeydeki gibi ince bir pürüz.",
  "Whole window": "Tüm pencere",
  "Sidebar only": "Yalnızca kenar çubuğu",
  "Texture strength": "Doku yoğunluğu",
  "From barely there to clearly grainy.": "Belli belirsizden belirgine.",
  "Closing the window": "Pencereyi kapatma",
  "When you close the window": "Pencereyi kapattığınızda",
  "Ask each time": "Her seferinde sor",
  "Netwend asks which you want, and can remember it.": "Netwend hangisini istediğinizi sorar ve seçiminizi hatırlayabilir.",
  "Keep running in the menu bar": "Menü çubuğunda çalışmaya devam et",
  "Keep running in the notification area": "Bildirim alanında çalışmaya devam et",
  "A running profile keeps working; the icon opens the window again or quits.":
    "Çalışan profil çalışmayı sürdürür; simge pencereyi yeniden açar veya uygulamadan çıkar.",
  "Quit Netwend": "Netwend'den çık",
  "Stops a running profile and puts your settings back.": "Çalışan profili durdurur ve ayarlarınızı eski haline getirir.",
  "Startup": "Başlangıç",
  "Open when you log in": "Oturum açtığınızda başlat",
  "Open when you sign in": "Oturum açtığınızda başlat",
  "Starts in the menu bar, without the window.": "Pencere açılmadan menü çubuğunda başlar.",
  "Starts in the notification area, without the window.": "Pencere açılmadan bildirim alanında başlar.",
  "Open at login": "Oturum açılışında başlat",
  "{value}%": "yüzde {value}",
  "Keep Netwend running?": "Netwend çalışmaya devam etsin mi?",
  "In the menu bar, a running profile keeps working, and the icon brings the window back. Quitting stops it and puts your settings back.":
    "Menü çubuğundayken çalışan profil çalışmayı sürdürür ve simge pencereyi geri getirir. Çıkarsanız profil durur ve ayarlarınız eski haline döner.",
  "In the notification area, a running profile keeps working, and the icon brings the window back. Quitting stops it and puts your settings back.":
    "Bildirim alanındayken çalışan profil çalışmayı sürdürür ve simge pencereyi geri getirir. Çıkarsanız profil durur ve ayarlarınız eski haline döner.",
  "Remember my choice; change it in Settings": "Seçimimi hatırla; Ayarlar'dan değiştirebilirsiniz",
  "Quit": "Çık",
  "Keep running": "Çalışmaya devam et",

  // Netwend Tunnel
  "Netwend Tunnel": "Netwend Tüneli",
  "Netwend Tunnel (WARP)": "Netwend Tüneli (WARP)",
  "Netwend Tunnel (your proxy)": "Netwend Tüneli (kendi proxy'niz)",
  "Netwend Tunnel (WireGuard)": "Netwend Tüneli (WireGuard)",
  "Netwend Tunnel is active for {apps}": "Netwend Tüneli etkin: {apps}",
  "Tunnel proxy": "Tünel proxy'si",
  "via Cloudflare WARP": "Cloudflare WARP üzerinden",
  "Turn on Netwend Tunnel?": "Netwend Tüneli açılsın mı?",
  "Netwend Tunnel connects this profile's apps through Cloudflare's WARP network, without the WARP app. It needs a WARP registration of its own: an anonymous device that Netwend creates with Cloudflare once and keeps in its data folder.":
    "Netwend Tüneli bu profilin uygulamalarını WARP uygulaması olmadan, Cloudflare'in WARP ağı üzerinden bağlar. Bunun için ayrı bir WARP kaydı gerekir: Netwend'in Cloudflare'de bir kez oluşturduğu ve kendi veri klasöründe sakladığı anonim bir cihaz.",
  "Registering accepts Cloudflare's terms. Cloudflare can stop serving Netwend Tunnel at any time.":
    "Kaydolmak Cloudflare'in koşullarını kabul etmek demektir. Cloudflare, Netwend Tüneli'ne hizmet vermeyi istediği zaman durdurabilir.",
  "Read Cloudflare's terms": "Cloudflare'in koşullarını oku",
  "Agree and register": "Kabul et ve kaydol",
  "Registering...": "Kaydolunuyor...",
  "WARP registration didn't work": "WARP kaydı yapılamadı",

  // Overview routes
  "Starting the proxy": "Proxy başlatılıyor",
  "The whole internet through Netwend Tunnel, with no apps to choose: Netwend points this computer's proxy settings at it, so browsers and apps that follow them go out through it. Voice keeps connecting directly.":
    "Uygulama seçmeden tüm internet Netwend Tüneli üzerinden: Netwend bu bilgisayarın proxy ayarlarını tünele yönlendirir, böylece bu ayarlara uyan tarayıcılar ve uygulamalar onun üzerinden çıkar. Ses yine doğrudan bağlanır.",
  "Netwend Tunnel, whole internet": "Netwend Tüneli, tüm internet",
  "Netwend points this computer's proxy settings at Netwend Tunnel, which uses Cloudflare's WARP network. Browsers and apps that follow them go through it; voice keeps connecting directly. Turning off puts the settings back.":
    "Netwend bu bilgisayarın proxy ayarlarını Cloudflare'in WARP ağını kullanan Netwend Tüneli'ne yönlendirir. Bu ayarlara uyan tarayıcılar ve uygulamalar onun üzerinden geçer; ses yine doğrudan bağlanır. Kapattığınızda ayarlar eski haline döner.",
  "This build of Netwend has no Netwend Tunnel.": "Netwend'in bu sürümünde Netwend Tüneli yok.",
  "Netwend Tunnel is active": "Netwend Tüneli etkin",
  "Browsers and apps that follow the system proxy go through Netwend Tunnel.":
    "Sistem proxy'sine uyan tarayıcılar ve uygulamalar Netwend Tüneli üzerinden geçiyor.",
  "The internet works, but Discord doesn't answer through Netwend Tunnel.":
    "İnternet çalışıyor ama Discord, Netwend Tüneli üzerinden yanıt vermiyor.",
  "Only the apps you choose take the route; Netwend opens them for you. Everything else connects directly.":
    "Rotayı yalnızca seçtiğiniz uygulamalar kullanır; Netwend onları sizin için açar. Geri kalan her şey doğrudan bağlanır.",
  "Apps that take the route": "Rotayı kullanacak uygulamalar",
  "Choose one or more, such as Google Chrome.": "Google Chrome gibi bir ya da daha fazla uygulama seçin.",
  "Choose one or more apps, such as Google Chrome. Only they take the route.":
    "Google Chrome gibi bir ya da daha fazla uygulama seçin. Rotayı yalnızca onlar kullanır.",
  "Choose apps": "Uygulama seç",
  "Change apps": "Uygulamaları değiştir",
  "You can turn this on once Cloudflare WARP is installed. Discord and Apps work without it, through Netwend Tunnel.":
    "Cloudflare WARP kuruluyken bunu açabilirsiniz. Discord ve Uygulamalar onsuz da Netwend Tüneli üzerinden çalışır.",
  "You can turn this on once Cloudflare WARP is installed. Apps works without it, through Netwend Tunnel.":
    "Cloudflare WARP kuruluyken bunu açabilirsiniz. Uygulamalar onsuz da Netwend Tüneli üzerinden çalışır.",
  "Only Discord takes the route, and Netwend opens it for you. Everything else, voice included, connects directly.":
    "Yalnızca Discord bu rotayı kullanır ve Netwend onu sizin için açar. Ses dahil geri kalan her şey doğrudan bağlanır.",
  "Cloudflare WARP carries all of this computer's traffic, voice and video included. Turning it off puts your WARP settings back.":
    "Cloudflare WARP, sesli ve görüntülü görüşmeler dahil bu bilgisayarın tüm trafiğini taşır. Kapattığınızda WARP ayarlarınız eski haline döner.",
  "Netwend adds a profile for Discord and opens Discord through it.": "Netwend, Discord için bir profil ekler ve Discord'u onun üzerinden açar.",
  "Discord isn't installed": "Discord yüklü değil",
  "Install Discord, then connect again.": "Discord'u yükleyin, sonra yeniden bağlanın.",

  // Opening apps
  "{name} opened": "{name} açıldı",
  "{name} restarted through Netwend": "{name}, Netwend üzerinden yeniden başlatıldı",
  "{name} is already open through Netwend": "{name} zaten Netwend üzerinden açık",
  "{name} is open without Netwend": "{name}, Netwend olmadan açık",
  "Restart it so its connections go through Netwend.": "Bağlantılarının Netwend üzerinden geçmesi için yeniden başlatın.",
  "Restart": "Yeniden başlat",
  "{name} is no longer where the profile says": "{name}, profilde yazan yerde artık yok",
  "{name} didn't open": "{name} açılmadı",
  "{apps} can't connect until restarted": "{apps} yeniden başlatılana kadar bağlanamaz",
  "The route it was opened through is off.": "Açıldığı rota kapalı.",
  "{name} restarted without Netwend": "{name}, Netwend olmadan yeniden başlatıldı",
  "{name} didn't restart": "{name} yeniden başlatılamadı",
  "Restart {apps} before quitting?": "Çıkmadan önce {apps} yeniden başlatılsın mı?",
  "It's open through Netwend and can't connect once Netwend quits. Restarting closes it and opens it again without Netwend.": "Netwend üzerinden açık ve Netwend kapanınca bağlanamaz. Yeniden başlatmak onu kapatır ve Netwend olmadan yeniden açar.",
  "Quit without restarting": "Yeniden başlatmadan çık",
  "Restart and quit": "Yeniden başlat ve çık",
  "This network isn't going through Netwend": "Bu ağ Netwend üzerinden geçmiyor",
  "macOS didn't let Netwend change its proxy. Disconnect and connect again to turn the route on here.": "macOS, Netwend'in bu ağın proxy ayarını değiştirmesine izin vermedi. Rotayı burada açmak için bağlantıyı kesip yeniden bağlanın.",

  // Settings, Netwend Tunnel
  "Where Netwend Tunnel goes out": "Netwend Tüneli'nin çıkış yolu",
  "Cloudflare's network, free. The first connection registers with Cloudflare, which accepts its terms.":
    "Cloudflare'in ağı, ücretsiz. İlk bağlantı Cloudflare'e kaydolur; bu, Cloudflare'in koşullarını kabul etmek demektir.",
  "Your own proxy": "Kendi proxy'niz",
  "A SOCKS5 or HTTP proxy you run or pay for.": "Kendi çalıştırdığınız ya da ücretini ödediğiniz bir SOCKS5 veya HTTP proxy.",
  "Your own WireGuard server": "Kendi WireGuard sunucunuz",
  "This build of Netwend can't connect to WireGuard.": "Netwend'in bu sürümü WireGuard'a bağlanamaz.",
  "From your VPN provider or your own server: its configuration file, as WireGuard apps take it.":
    "VPN sağlayıcınızdan ya da kendi sunucunuzdan: WireGuard uygulamalarının aldığı yapılandırma dosyası.",
  "Proxy type": "Proxy türü",
  "Server and port, such as proxy.example.com:1080": "Sunucu ve port, örneğin proxy.example.com:1080",
  "Proxy server": "Proxy sunucusu",
  "Username, if it asks for one": "Kullanıcı adı, istiyorsa",
  "Username": "Kullanıcı adı",
  "Password": "Parola",
  "Netwend keeps these in its settings file on this computer, and connects to the proxy for you; apps only see Netwend.":
    "Netwend bunları bu bilgisayardaki ayar dosyasında tutar ve proxy'ye sizin yerinize bağlanır; uygulamalar yalnızca Netwend'i görür.",
  "Use this proxy": "Bu proxy'yi kullan",
  "A configuration is kept. Paste another to replace it.": "Kayıtlı bir yapılandırma var. Değiştirmek için başka birini yapıştırın.",
  "WireGuard configuration": "WireGuard yapılandırması",
  "Kept in Netwend's data folder, readable only by your user. Only Netwend's own connections use it; WireGuard isn't installed on this computer.":
    "Netwend'in veri klasöründe, yalnızca sizin kullanıcınızın okuyabileceği şekilde tutulur. Onu yalnızca Netwend'in kendi bağlantıları kullanır; bu bilgisayara WireGuard kurulmaz.",
  "Remove": "Kaldır",
  "Use WireGuard": "WireGuard'ı kullan",
  "Discord, Apps, and Proxy on the Overview go through it. A route that is on keeps its way until you connect again.":
    "Genel Bakış'taki Discord, Uygulamalar ve Proxy bunun üzerinden geçer. Açık bir rota, yeniden bağlanana kadar eski yolunu korur.",
  "Saved.": "Kaydedildi.",
  "your own proxy": "kendi proxy'niz",
  "your WireGuard server": "WireGuard sunucunuz",
  "Netwend points this computer's proxy settings at Netwend Tunnel, which goes out through {exit}. Browsers and apps that follow them go through it; voice keeps connecting directly. Turning off puts the settings back.":
    "Netwend bu bilgisayarın proxy ayarlarını {exit} üzerinden çıkan Netwend Tüneli'ne yönlendirir. Bu ayarlara uyan tarayıcılar ve uygulamalar onun üzerinden geçer; ses yine doğrudan bağlanır. Kapattığınızda ayarlar eski haline döner.",
  "Netwend opens {apps} through Netwend Tunnel, which goes out through {exit}. Everything else, voice included, connects directly.":
    "Netwend şunları {exit} üzerinden çıkan Netwend Tüneli ile açar: {apps}. Ses dahil geri kalan her şey doğrudan bağlanır.",
};
