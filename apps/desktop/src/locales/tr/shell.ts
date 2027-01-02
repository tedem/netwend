/** Turkish for the window itself, Connection, and Settings, keyed by the English text and grouped by the file that says it first. */
export const shell: Record<string, string> = {
  // App.tsx
  "This network isn't going through Netwend": "Bu ağ Netwend üzerinden geçmiyor",
  "The system didn't let Netwend change its proxy. Disconnect and connect again to turn the route on here.":
    "Sistem, Netwend'in bu ağın proxy ayarını değiştirmesine izin vermedi. Rotayı burada açmak için bağlantıyı kesip yeniden bağlanın.",
  "Netwend didn't quit": "Netwend'den çıkılamadı",
  "It couldn't put this computer's settings back, so it kept running. Quit again to quit anyway; the settings then stay as they are.":
    "Netwend bu bilgisayarın ayarlarını eski haline getiremediği için çalışmaya devam etti. Yine de çıkmak için yeniden çıkın; o zaman ayarlar olduğu gibi kalır.",
  "Settings weren't saved": "Ayarlar kaydedilemedi",
  "That didn't work": "İşlem başarısız oldu",
  "WARP registration didn't work": "WARP kaydı yapılamadı",
  "Netwend can't read its settings": "Netwend ayarlarını okuyamıyor",
  "Fix the config file, then check again. Nothing on your system was changed.":
    "Yapılandırma dosyasını düzeltip yeniden kontrol edin. Sisteminizde hiçbir şey değiştirilmedi.",
  "Check again": "Yeniden kontrol et",
  "Loading": "Yükleniyor",
  "Netwend can't read its state right now, so this may be out of date: {error}":
    "Netwend şu an durumunu okuyamıyor, bu yüzden buradakiler güncel olmayabilir: {error}",
  "Netwend can't read its preferences": "Netwend tercihlerini okuyamıyor",
  "Try again": "Yeniden dene",
  "Notifications": "Bildirimler",
  "Close": "Kapat",

  // components/AppPicker.tsx
  "Search apps": "Uygulama ara",
  "Looking for apps": "Uygulamalar aranıyor",
  "No app matches.": "Eşleşen uygulama yok.",
  "Works with Netwend": "Netwend ile çalışır",
  "May ignore the route": "Rotayı yok sayabilir",

  // components/CloseDialog.tsx
  "In the menu bar, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.":
    "Menü çubuğundayken bağlantı açık kalır ve simge pencereyi geri getirir. Çıkarsanız bağlantı kesilir ve ayarlarınız eski haline döner.",
  "In the notification area, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.":
    "Bildirim alanındayken bağlantı açık kalır ve simge pencereyi geri getirir. Çıkarsanız bağlantı kesilir ve ayarlarınız eski haline döner.",
  "In the system tray, Netwend stays connected, and the icon brings the window back. Quitting disconnects and puts your settings back.":
    "Sistem tepsisindeyken bağlantı açık kalır ve simge pencereyi geri getirir. Çıkarsanız bağlantı kesilir ve ayarlarınız eski haline döner.",
  "Keep Netwend running?": "Netwend çalışmaya devam etsin mi?",
  "Remember my choice; change it in Settings": "Seçimimi hatırla; Ayarlar'dan değiştirebilirsiniz",
  "Quit": "Çık",
  "Keep running": "Çalışmaya devam et",

  // components/QuitDialog.tsx
  "Restart {apps} before quitting?": "Çıkmadan önce {apps} yeniden başlatılsın mı?",
  "It's open through Netwend and can't connect once Netwend quits. Restarting closes it and opens it again without Netwend.":
    "Netwend üzerinden açık ve Netwend kapanınca bağlanamaz. Yeniden başlatmak onu kapatır ve Netwend olmadan yeniden açar.",
  "They're open through Netwend and can't connect once Netwend quits. Restarting closes them and opens them again without Netwend.":
    "Netwend üzerinden açıklar ve Netwend kapanınca bağlanamazlar. Yeniden başlatmak onları kapatır ve Netwend olmadan yeniden açar.",
  "Cancel": "İptal",
  "Quit without restarting": "Yeniden başlatmadan çık",
  "Restart and quit": "Yeniden başlat ve çık",

  // components/TopBar.tsx
  "Connection": "Bağlantı",
  "Checkup": "Teşhis",
  "Monitor": "İzleme",
  "Tests": "Testler",
  "Settings": "Ayarlar",
  "(measuring)": "(ölçülüyor)",
  "Sections": "Bölümler",
  "Update to v{version}": "Güncelle: v{version}",

  // components/UpdateDialog.tsx
  "Downloading...": "İndiriliyor...",
  "Downloading... {percent}": "İndiriliyor... {percent}",
  "Installing...": "Kuruluyor...",
  "Update Netwend to v{version}?": "Netwend v{version} sürümüne güncellensin mi?",
  "Netwend downloads the new version, closes, and opens again. Your settings and chosen apps stay.":
    "Netwend yeni sürümü indirir, kapanır ve yeniden açılır. Ayarlarınız ve seçtiğiniz uygulamalar kalır.",
  "The route that is on now is turned off, so connect again afterward.": "Şu an açık olan rota kapatılır; sonrasında yeniden bağlanın.",
  "{apps} closes and opens again without Netwend, so save your work there first.":
    "{apps} kapanıp Netwend olmadan yeniden açılır; önce oradaki işinizi kaydedin.",
  "{apps} close and open again without Netwend, so save your work in them first.":
    "{apps} kapanıp Netwend olmadan yeniden açılır; önce onlardaki işinizi kaydedin.",
  "Download": "İndirme",
  "The update didn't install": "Güncelleme kurulamadı",
  "You can still download it from its page on GitHub.": "Yine de GitHub'daki sayfasından indirebilirsiniz.",
  "Open its page": "Sayfasını aç",
  "What's new": "Yenilikler",
  "Later": "Daha sonra",
  "Update and reopen": "Güncelle ve yeniden aç",

  // components/WarpTermsDialog.tsx
  "Turn on Netwend Tunnel?": "Netwend Tüneli açılsın mı?",
  "Netwend Tunnel connects your chosen apps through Cloudflare's WARP network, without the WARP app.":
    "Netwend Tüneli seçtiğiniz uygulamaları WARP uygulaması olmadan, Cloudflare'in WARP ağı üzerinden bağlar.",
  "Netwend Tunnel connects browsers and apps that follow the system's proxy settings through Cloudflare's WARP network, without the WARP app.":
    "Netwend Tüneli, sistemin proxy ayarlarına uyan tarayıcıları ve uygulamaları WARP uygulaması olmadan, Cloudflare'in WARP ağı üzerinden bağlar.",
  "It needs a WARP registration of its own: an anonymous device that Netwend creates with Cloudflare once and keeps in its data folder.":
    "Bunun için ayrı bir WARP kaydı gerekir: Netwend'in Cloudflare'de bir kez oluşturduğu ve kendi veri klasöründe sakladığı anonim bir cihaz.",
  "Registering accepts Cloudflare's terms. Cloudflare can stop serving Netwend Tunnel at any time.":
    "Kaydolmak Cloudflare'in koşullarını kabul etmek demektir. Cloudflare, Netwend Tüneli'ne hizmet vermeyi istediği zaman durdurabilir.",
  "Read Cloudflare's terms": "Cloudflare'in koşullarını oku",
  "Registering...": "Kaydolunuyor...",
  "Agree and register": "Kabul et ve kaydol",

  // components/ui.tsx
  "Copied": "Kopyalandı",
  "Copy": "Kopyala",
  "Copy report": "Raporu kopyala",

  // connection.ts
  "This build of Netwend has no Netwend Tunnel.": "Netwend'in bu sürümünde Netwend Tüneli yok.",
  "This build of Netwend has no Tor.": "Netwend'in bu sürümünde Tor yok.",
  "Cloudflare WARP isn't installed.": "Cloudflare WARP kurulu değil.",
  "Chosen apps take Netwend Tunnel while it goes out your own way.":
    "Tünel kendi çıkış yolunuzu kullanırken seçili uygulamalar Netwend Tüneli'nden geçer.",
  "The config file has no profile for this.": "Yapılandırma dosyasında bunun için bir profil yok.",
  "No answer from {sites}. If your network blocks it, connecting may get past that.":
    "Yanıt vermeyen: {sites}. Ağınız engelliyorsa bağlanmak bu engeli aşabilir.",
  "No answer from {sites} without a tunnel. Netwend Tunnel may get through; sites then see its address instead of yours.":
    "Tünelsiz yanıt vermeyen: {sites}. Netwend Tüneli ulaşabilir; o zaman siteler sizin adresiniz yerine tünelinkini görür.",
  "No answer from {sites} through Tor. Some sites refuse connections from it.":
    "Tor üzerinden yanıt vermeyen: {sites}. Bazı siteler Tor'dan gelen bağlantıları reddeder.",
  "No answer from {sites} this way either. The site itself may be down.": "Bu yolla da yanıt vermeyen: {sites}. Sitenin kendisi çalışmıyor olabilir.",

  // describe.ts
  "Direct": "Doğrudan",
  "Whole computer": "Tüm bilgisayar",
  "Chosen apps": "Seçili uygulamalar",
  "your own proxy": "kendi proxy'niz",
  "your WireGuard server": "WireGuard sunucunuz",
  "Cloudflare's network": "Cloudflare ağı",
  "{first} and {second}": "{first} ve {second}",
  "{first}, {second}, and {count} more": "{first}, {second} ve {count} tane daha",

  // hooks/useAppLauncher.ts
  "{name} opened": "{name} açıldı",
  "{name} restarted through Netwend": "{name}, Netwend üzerinden yeniden başlatıldı",
  "{name} is already open through Netwend": "{name} zaten Netwend üzerinden açık",
  "{name} is open without Netwend": "{name}, Netwend olmadan açık",
  "Restart it so its connections go through Netwend.": "Bağlantılarının Netwend üzerinden geçmesi için yeniden başlatın.",
  "Restart": "Yeniden başlat",
  "{name} is no longer where it was": "{name} artık eski yerinde değil",
  "{name} didn't open": "{name} açılmadı",
  "The app didn't open": "Uygulama açılamadı",
  "{name} restarted without Netwend": "{name}, Netwend olmadan yeniden başlatıldı",
  "{name} didn't restart": "{name} yeniden başlatılamadı",
  "{apps} can't connect until restarted": "{apps} yeniden başlatılana kadar bağlanamaz",
  "The route it was opened through is off.": "Açıldığı rota kapalı.",
  "The route they were opened through is off.": "Açıldıkları rota kapalı.",

  // hooks/useConnectionCheck.ts
  "The connection check didn't run": "Bağlantı kontrolü çalışmadı",

  // hooks/useRelease.ts
  "Netwend v{version} is out": "Netwend v{version} çıktı",
  "It can be installed from here, without downloading Netwend again.": "Netwend'i yeniden indirmeden buradan kurabilirsiniz.",
  "Update": "Güncelle",

  // components/OpenAppDialog.tsx
  "Open {name} when connected?": "Bağlanınca {name} açılsın mı?",
  "Netwend can open it for you each time you connect. It remembers your answer, and you can change it in Settings.":
    "Netwend her bağlandığınızda uygulamayı sizin için açabilir. Yanıtınızı hatırlar, Ayarlar'dan değiştirebilirsiniz.",

  // The router's page, in App.tsx
  "Your browser can't reach your router right now": "Tarayıcınız şu an modeminize ulaşamaz",
  "The whole computer is connected through a tunnel, which leaves your own network. Disconnect first.":
    "Tüm bilgisayar bir tünel üzerinden bağlı ve tünel kendi ağınızın dışına çıkıyor. Önce bağlantıyı kesin.",
  "Your router's page opens in your browser": "Modeminizin arayüzü tarayıcınızda açılıyor",
  "The user name and password are often on a label on the router. Netwend never sees them.":
    "Kullanıcı adı ve parola çoğu zaman modemin üzerindeki etikette yazar. Netwend bunları hiçbir zaman görmez.",
  "Your router's page didn't open": "Modeminizin arayüzü açılamadı",
  "Netwend finds its address and opens it in your browser. You sign in there yourself.":
    "Netwend adresini kendisi bulur ve tarayıcınızda açar. Oturumu orada siz açarsınız.",
  "Your router": "Modeminiz",
  "Router page": "Modem arayüzü",
  "Open page": "Sayfayı aç",

  // screens/Connection.tsx
  "Why is my internet slow?": "İnternetim neden yavaş?",
  "Your internet works as usual. Press the button to connect.": "İnternetiniz her zamanki gibi çalışıyor. Bağlanmak için düğmeye basın.",
  "The settings of the last route are still in place": "Son rotanın ayarları hâlâ yerinde duruyor",
  "Put them back": "Geri al",
  "Press the button to disconnect": "Bağlantıyı kesmek için düğmeye basın",
  "Your own connection": "Kendi bağlantınız",
  "Browsers and apps": "Tarayıcılar ve uygulamalar",
  "Only the ones you choose": "Yalnızca seçtikleriniz",
  "No tunnel": "Tünelsiz",
  "Recommended": "Önerilen",
  "Connects directly and gets past blocks. Your IP address doesn't change.": "Doğrudan bağlanır, engeli aşar. IP adresiniz değişmez.",
  "Netwend Tunnel": "Netwend Tüneli",
  "Goes out through {exit}, for blocks the first one can't get past.": "{exit} üzerinden çıkar. Tünelsiz aşılamayan engeller için.",
  "Hides your IP address: Sites see a Tor server's instead. Slower, and voice doesn't go through it. The first connection can take a minute.":
    "IP adresinizi gizler: Siteler sizinki yerine bir Tor sunucusunun adresini görür. Daha yavaştır ve sesi taşımaz. İlk bağlantı bir dakika sürebilir.",
  "WARP app": "WARP uygulaması",
  "Carries all traffic, voice included.": "Ses dahil tüm trafiği taşır.",
  "The apps go out through Cloudflare's WARP app.": "Uygulamalar Cloudflare'in WARP uygulaması üzerinden çıkar.",
  "What to connect": "Ne bağlansın?",
  "Change apps": "Uygulamaları değiştir",
  "Choose apps": "Uygulama seç",
  "How to connect": "Nasıl bağlansın?",
  "Connect": "Bağlan",
  "Connect again": "Yeniden bağlan",
  "Switch to this": "Buna geç",
  "Disconnect": "Bağlantıyı kes",

  // screens/Settings.tsx
  "Makes menus, notifications, and dialogs solid.": "Menüleri, bildirimleri ve iletişim kutularını opak yapar.",
  "Keep running in the menu bar": "Menü çubuğunda çalışmaya devam et",
  "Starts in the menu bar, without the window.": "Pencere açılmadan menü çubuğunda başlar.",
  "Open when you log in": "Oturum açtığınızda başlat",
  "Keep running in the notification area": "Bildirim alanında çalışmaya devam et",
  "Starts in the notification area, without the window.": "Pencere açılmadan bildirim alanında başlar.",
  "Open when you sign in": "Oturum açtığınızda başlat",
  "Keep running in the system tray": "Sistem tepsisinde çalışmaya devam et",
  "Starts in the system tray, without the window.": "Pencere açılmadan sistem tepsisinde başlar.",
  "Appearance": "Görünüm",
  "Language": "Dil",
  "System uses Turkish when your computer is in Turkish, and English otherwise.":
    "Sistem seçeneği, bilgisayarınız Türkçe ise Türkçe, değilse İngilizce kullanır.",
  "System": "Sistem",
  "Theme": "Tema",
  "System follows your computer's light or dark setting as it changes.": "Sistem seçeneği, bilgisayarınızın açık veya koyu ayarını değiştikçe izler.",
  "Light": "Açık",
  "Dark": "Koyu",
  "Reduce transparency": "Saydamlığı azalt",
  "Connecting a single app": "Tek uygulamayla bağlanma",
  "Outage log": "Kesinti günlüğü",
  "Keep a log of outages": "Kesintilerin günlüğünü tut",
  "Asks 1.1.1.1 or 8.8.8.8 for an answer every 15 seconds while Netwend runs. The log stays on this computer for 30 days.":
    "Netwend açıkken 15 saniyede bir 1.1.1.1 veya 8.8.8.8 adresinden yanıt ister. Günlük yalnızca bu bilgisayarda, 30 gün kalır.",
  "Delete the log": "Günlüğü sil",
  "The log is empty.": "Günlük boş.",
  "Removes every outage recorded so far.": "Şimdiye kadar kaydedilen tüm kesintileri kaldırır.",
  "Delete": "Sil",
  "Delete for good?": "Kalıcı olarak silinsin mi?",
  "When you connect with one chosen app": "Tek seçili uygulamayla bağlandığınızda",
  "Ask the next time": "Bir sonraki seferde sor",
  "Netwend asks before it connects, and remembers your answer.": "Netwend bağlanmadan önce sorar ve yanıtınızı hatırlar.",
  "Open it": "Uygulama açılsın",
  "One that is already open without Netwend is offered a restart.": "Netwend olmadan zaten açıksa yeniden başlatma seçeneği çıkar.",
  "Don't open it": "Uygulama açılmasın",
  "You open it from the Connection screen.": "Uygulamayı Bağlantı ekranından siz açarsınız.",
  "Closing the window": "Pencereyi kapatma",
  "When you close the window": "Pencereyi kapattığınızda",
  "Ask each time": "Her seferinde sor",
  "Netwend asks which you want, and can remember it.": "Netwend hangisini istediğinizi sorar ve seçiminizi hatırlayabilir.",
  "The connection stays on; the icon opens the window again or quits.": "Bağlantı açık kalır; simge pencereyi yeniden açar veya uygulamadan çıkar.",
  "Quit Netwend": "Netwend'den çık",
  "Disconnects and puts your settings back.": "Bağlantıyı keser ve ayarlarınızı eski haline getirir.",
  "Startup": "Başlangıç",
  "About": "Hakkında",
  "Version": "Sürüm",
  "Check now": "Şimdi kontrol et",
  "Look for new versions": "Yeni sürümleri kontrol et",
  "Asks GitHub when Netwend opens and every six hours. Nothing about you or this computer is sent.":
    "Netwend açılırken ve altı saatte bir GitHub'a sorar. Sizinle ya da bu bilgisayarla ilgili hiçbir şey gönderilmez.",
  "Made by": "Yapımcı",
  "Checking GitHub for the latest version...": "En son sürüm GitHub'da kontrol ediliyor...",
  "Netwend hasn't asked GitHub for the latest version yet.": "Netwend en son sürümü GitHub'a henüz sormadı.",
  "Latest version unknown: GitHub didn't answer, or there is no release yet.":
    "En son sürüm bilinmiyor: GitHub yanıt vermedi ya da henüz bir sürüm yok.",
  "A new version is out: v{latest}.": "Yeni sürüm çıktı: v{latest}.",
  "This is the latest version.": "En son sürümü kullanıyorsunuz.",

  // screens/connection/AppsDialog.tsx
  "The new list counts the next time you open the apps from here.": "Yeni liste, uygulamaları buradan bir sonraki açışınızda geçerli olur.",
  "Choose one or more, such as Google Chrome.": "Google Chrome gibi bir ya da daha fazla uygulama seçin.",
  "Save": "Kaydet",

  // screens/connection/Launcher.tsx
  "Open an app": "Uygulama aç",
  "Open {name}": "{name} uygulamasını aç",
  "An app goes through Netwend when you open it here.": "Uygulama, buradan açtığınızda Netwend'den geçer.",

  // screens/connection/Picker.tsx
  "On now": "Şu an açık",

  // screens/connection/Sites.tsx
  "Answers": "Yanıt veriyor",
  "Such as example.com": "Örneğin example.com",
  "Examples": "Örnekler",
  "Add {host}": "{host} ekle",
  "Netwend checks whether it answers, and how fast.": "Netwend yanıt verip vermediğine ve ne kadar hızlı yanıt verdiğine bakar.",
  "Choose Netwend Tunnel": "Netwend Tüneli'ni seç",
  "Internet": "İnternet",
  "No answer": "Yanıt yok",
  "Copy host": "Sunucuyu kopyala",
  "Sent": "Gönderim",
  "Through Netwend": "Netwend üzerinden",
  "Directly": "Doğrudan",
  "Result": "Sonuç",
  "HTTPS answered": "HTTPS yanıt verdi",
  "Typical": "Olağan",
  "Checking": "Kontrol ediliyor",
  "Add a site": "Site ekle",
  "That isn't a site's address. Write it as in example.com.": "Bu bir site adresi değil. Şöyle yazın: example.com.",

  // screens/settings/Installation.tsx
  "This installation": "Bu kurulum",
  "Engine": "Motor",
  "Running {profile} ({mode})": "{profile} çalışıyor ({mode})",
  "Stopped": "Durduruldu",
  "Listening on": "Dinlenen adres",
  "Adapter": "Bağdaştırıcı",
  "Turned on by Netwend; disconnecting puts the old settings back.": "Netwend açtı; bağlantıyı kestiğinizde eski ayarlar geri gelir.",
  "Turned on by you, or by WARP itself.": "Siz ya da WARP'ın kendisi açtı.",
  "Config file": "Yapılandırma dosyası",
  "Not created yet; defaults are in use.": "Henüz oluşturulmadı; varsayılanlar kullanılıyor.",
  "State file": "Durum dosyası",
  "Copy: {term}": "Kopyala: {term}",

  // screens/settings/RemoveData.tsx
  "Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, move it to the Trash.":
    "Netwend bağlantıyı keser, seçtiğiniz uygulamaları ve ayarlarınızı unutur. Bu işlem geri alınamaz. Uygulamanın kendisi kalır; kaldırmak için Çöp Sepeti'ne taşıyın.",
  "Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, uninstall it in Windows Settings, under Apps.":
    "Netwend bağlantıyı keser, seçtiğiniz uygulamaları ve ayarlarınızı unutur. Bu işlem geri alınamaz. Uygulamanın kendisi kalır; kaldırmak için Windows Ayarları'ndaki Uygulamalar bölümünü kullanın.",
  "Netwend disconnects and forgets your chosen apps and settings. This can't be undone. The app itself stays; to remove it, uninstall its package.":
    "Netwend bağlantıyı keser, seçtiğiniz uygulamaları ve ayarlarınızı unutur. Bu işlem geri alınamaz. Uygulamanın kendisi kalır; kaldırmak için paketini kaldırın.",
  "Netwend's files": "Netwend'in dosyaları",
  "These folders and everything in them will be deleted:": "Bu klasörler ve içindeki her şey silinecek:",
  "Deleting": "Siliniyor",
  "Delete files": "Dosyaları sil",
  "Netwend's files are deleted. It's running with default settings.": "Netwend'in dosyaları silindi. Varsayılan ayarlarla çalışıyor.",
  "Netwend has no files on this computer.": "Netwend'in bu bilgisayarda dosyası yok.",
  "Settings, and files left by earlier versions. You'll see the list before anything is deleted.":
    "Ayarlar ve önceki sürümlerden kalan dosyalar. Herhangi bir şey silinmeden önce listeyi göreceksiniz.",
  "Remove Netwend's files": "Netwend'in dosyalarını kaldır",

  // screens/settings/TunnelSection.tsx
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
  "Server and port, such as proxy.example.com:1080": "Sunucu ve bağlantı noktası, örneğin proxy.example.com:1080",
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
  "Netwend Tunnel on the Connection screen goes out this way. A connection that is on keeps its way until you connect again.":
    "Bağlantı ekranındaki Netwend Tüneli bu yoldan çıkar. Açık bir bağlantı, yeniden bağlanana kadar eski yolunu korur.",
  "Saved.": "Kaydedildi.",

  // status.ts
  "Netwend proxy": "Netwend proxy",
  "whole computer": "tüm bilgisayar",
  "Only these apps take the route. Everything else connects directly.":
    "Bu rotayı yalnızca bu uygulamalar kullanıyor. Geri kalan her şey doğrudan bağlanıyor.",
  "Browsers and apps connect straight to each site, past blocks that read its name. Your IP address doesn't change.":
    "Tarayıcılar ve uygulamalar her siteye doğrudan bağlanıyor ve site adını okuyan engelleri aşıyor. IP adresiniz değişmez.",
  "Browsers and apps go through Netwend Tunnel. Voice connects directly.":
    "Tarayıcılar ve uygulamalar Netwend Tüneli üzerinden geçiyor. Ses doğrudan bağlanıyor.",
  "Sites see the address of a Tor server instead of yours. Voice, and apps that ignore the system's proxy, still connect directly.":
    "Siteler sizinki yerine bir Tor sunucusunun adresini görüyor. Ses ve sistemin proxy ayarına uymayan uygulamalar yine doğrudan bağlanıyor.",
  "All of this computer's traffic goes through WARP, voice included.": "Ses dahil bu bilgisayarın tüm trafiği WARP üzerinden geçiyor.",
  "Apps set to Netwend's proxy go through it.": "Netwend proxy'sini kullanacak şekilde ayarlanan uygulamalar onun üzerinden geçiyor.",
  "Disconnecting": "Bağlantı kesiliyor",
  "Connecting": "Bağlanıyor",
  "This takes a few seconds.": "Bu birkaç saniye sürer.",
  "Asking the wider internet.": "İnternete soruluyor.",
  "WARP isn't connected": "WARP bağlı değil",
  "WARP reports \"{status}\". Open the WARP app, or connect again.": "WARP durumu: \"{status}\". WARP uygulamasını açın ya da yeniden bağlanın.",
  "No connection": "Bağlantı yok",
  "The wider internet didn't answer. Check your network.": "İnternet yanıt vermedi. Ağınızı kontrol edin.",
  "Connected": "Bağlı",
  "No answer came through Netwend. Connect again, or disconnect to see whether your own network works.":
    "Netwend üzerinden yanıt gelmedi. Yeniden bağlanın ya da kendi ağınızın çalışıp çalışmadığını görmek için bağlantıyı kesin.",
  "Some of its settings are still in place, so browsers and apps may not connect.":
    "Bazı ayarları hâlâ yerinde duruyor, bu yüzden tarayıcılar ve uygulamalar bağlanamayabilir.",
  "Your internet works as usual.": "İnternetiniz her zamanki gibi çalışıyor.",
  "Netwend is off": "Netwend kapalı",

  // components/Commands.tsx and the commands in App.tsx
  "Trace a route": "Rotayı izle",
  "Search commands": "Komut ara",
  "Commands": "Komutlar",
  "What do you want to do?": "Ne yapmak istiyorsunuz?",
  "Nothing matches.": "Eşleşen komut yok.",
  "Pause measuring": "Ölçümü duraklat",
  "Start measuring": "Ölçümü başlat",
  "Screen": "Ekran",
  "Use the light theme": "Açık temaya geç",
  "Use the dark theme": "Koyu temaya geç",
};
