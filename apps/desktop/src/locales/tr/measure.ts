/** Turkish for Monitor and Tests, keyed by the English text and grouped by the file that says it first. */
export const measure: Record<string, string> = {
  // format.ts
  "{value} ms": "{value} ms",

  // screens/Monitor.tsx
  "Steady": "Kararlı",
  "Uneven": "Dalgalı",
  "Poor": "Zayıf",
  "No data": "Veri yok",
  "The last minute, one sample a second.": "Son bir dakika, saniyede bir örnek.",
  "{host}: no answer in {sent} samples": "{host}: {sent} örnekte yanıt yok",
  "{host}: average {avg}, min {min}, max {max}, 95th {p95}, jitter {jitter}, loss {loss} ({lost} of {sent})":
    "{host}: ortalama {avg}, en az {min}, en çok {max}, 95. yüzdelik {p95}, jitter {jitter}, kayıp {loss} ({sent} örnekten {lost})",
  "{value}%": "%{value}",
  "Connection time, jitter, and loss to each host, measured once a second.": "Her sunucuya bağlantı süresi, jitter ve kayıp; saniyede bir ölçülür.",
  "Clear measurements": "Ölçümleri temizle",
  "Pause": "Duraklat",
  "Resume": "Devam et",
  "Start": "Başlat",
  "Each sample opens a TCP connection to port 443: setup time, not ICMP ping. A lost sample is an attempt that failed or took over two seconds. Samples take this computer's own route: through WARP while the WARP app connects the whole computer, directly otherwise. Summary numbers cover the last minute; nothing is stored after you quit.":
    "Her örnek 443 numaralı bağlantı noktasına bir TCP bağlantısı açar: ölçülen, ICMP ping değil bağlantının kurulma süresidir. Kayıp örnek, başarısız olan ya da iki saniyeden uzun süren bir denemedir. Örnekler bu bilgisayarın kendi rotasını izler: tüm bilgisayar WARP uygulamasıyla bağlıyken WARP üzerinden, değilse doğrudan. Özet değerler son bir dakikayı kapsar; uygulamadan çıktığınızda hiçbir şey saklanmaz.",
  "{host} over time": "{host} zaman içinde",
  "lost": "kayıp",
  "Average": "Ortalama",
  "Min": "En az",
  "Max": "En çok",
  "95th": "95. yüzdelik",
  "95 of 100 samples were this fast or faster": "100 örnekten 95'i bu kadar hızlı ya da daha hızlıydı",
  "Jitter": "Jitter",
  "Average change between one sample and the next. Voice and games feel it before they feel latency.":
    "Bir örnekle sonraki arasındaki ortalama değişim. Sesli görüşmeler ve oyunlar bunu gecikmeden önce hisseder.",
  "Loss": "Kayıp",
  "{lost} of {sent} samples in the last minute were lost": "Son bir dakikadaki {sent} örnekten {lost} tanesi kayboldu",
  "-2 min": "-2 dk",
  "now": "şimdi",
  "Waiting for the first answer": "İlk yanıt bekleniyor",
  "Start to measure through your direct connection.": "Doğrudan bağlantınız üzerinden ölçmek için başlatın.",
  "Start to measure through {route}.": "{route} üzerinden ölçmek için başlatın.",
  "{host} isn't a host name or an address. Write it as in example.com or 1.1.1.1, without https:// or a path.":
    "{host} bir sunucu adı ya da adres değil. example.com ya da 1.1.1.1 gibi, https:// ve yol olmadan yazın.",
  "Hosts": "Sunucular",
  "Host": "Sunucu",
  "Add a host, such as a game server": "Bir sunucu ekleyin, örneğin bir oyun sunucusu",
  "Add a host": "Sunucu ekle",
  "Add": "Ekle",
  "Remove {host}": "{host} sunucusunu kaldır",

  // screens/Tests.tsx
  "Look at your connection, a site, or the line itself up close. Nothing here changes a setting.":
    "Bağlantınıza, bir siteye ya da hattın kendisine yakından bakın. Buradaki hiçbir şey bir ayarı değiştirmez.",
  "What to test": "Ne test edilsin?",
  "This connection": "Bu bağlantı",
  "A site": "Bir site",
  "Under load": "Yük altında",

  // screens/tests/LoadTest.tsx
  "Idle": "Boşta",
  "Upload": "Yükleme",
  "Measuring idle": "Boşta ölçülüyor",
  "Measuring download": "İndirme ölçülüyor",
  "Measuring upload": "Yükleme ölçülüyor",
  "Latency climbs a lot while the line is busy, so a download or an upload makes games and calls lag. The usual fix is on the router: Turn on Smart Queue Management (often called SQM, Smart QoS, fq_codel, or Cake). Without it, capping speed a little below the line's in the router's QoS settings helps.":
    "Hat meşgulken gecikme çok artıyor; bu yüzden bir indirme ya da yükleme oyunlarda ve görüşmelerde takılmaya yol açıyor. Çözüm genellikle yönlendiricidedir: Smart Queue Management'ı açın (çoğu zaman SQM, Smart QoS, fq_codel ya da Cake diye geçer). Bu yoksa yönlendiricinin QoS ayarlarında hızı hattın hızının biraz altında sınırlamak işe yarar.",
  "Latency rises a little under load. Most calls and games won't notice; competitive games might during big downloads.":
    "Gecikme yük altında biraz artıyor. Çoğu görüşme ve oyun bunu fark etmez; rekabetçi oyunlar büyük indirmeler sırasında fark edebilir.",
  "Latency barely moves when the line is busy: The router manages its queue well.":
    "Hat meşgulken gecikme neredeyse hiç değişmiyor: Yönlendirici kuyruğunu iyi yönetiyor.",
  "Latency under load": "Yük altında gecikme",
  "Grade: {grade}": "Not: {grade}",
  "+{added} when busy": "meşgulken +{added}",
  "{rpm} round trips a minute": "dakikada {rpm} gidiş-dönüş",
  "{phase}: {latency}": "{phase}: {latency}",
  "{phase}: {latency}, {speed} Mbit/s": "{phase}: {latency}, {speed} Mbit/sn",
  "Measure again": "Yeniden ölç",
  "Measure": "Ölç",
  "Games and calls stutter when the line is busy and the router queues too much: That's bufferbloat. This test times connections while idle, then while downloading and uploading as fast as the line allows. It takes about 25 seconds and moves test data, a few hundred megabytes on a fast line.":
    "Hat meşgulken yönlendirici çok fazla paketi kuyruğa alırsa oyunlar ve görüşmeler takılır: Buna bufferbloat denir. Bu test bağlantı sürelerini önce boştayken, sonra hattın izin verdiği en yüksek hızda indirme ve yükleme yapılırken ölçer. Yaklaşık 25 saniye sürer ve test verisi aktarır; hızlı bir hatta bu birkaç yüz megabayt eder.",
  "A route trace is running. The test can start when it ends.": "Bir rota izlemesi sürüyor. Test, izleme bitince başlayabilir.",
  "Latency samples over the test": "Test boyunca gecikme örnekleri",
  "Canceled before the test finished.": "Test bitmeden iptal edildi.",
  "{speed} Mbit/s": "{speed} Mbit/sn",
  "Measured through {route}, which adds its own tunnel; turn it off to see your line itself.":
    "{route} üzerinden ölçüldü; bu kendi tünelini ekler. Hattınızın kendisini görmek için kapatın.",

  // screens/tests/OneSite.tsx
  "Site or address": "Site veya adres",

  // screens/tests/PacketTest.tsx
  "Full-size packets get through, as on an ordinary connection.": "Tam boyutlu paketler sıradan bir bağlantıdaki gibi geçiyor.",
  "The tunnel sets this: It wraps each packet in its own, so it carries {mtu} bytes at most. That's expected and nothing to fix.":
    "Bunu tünel belirliyor: Her paketi kendi paketinin içine sardığı için en fazla {mtu} bayt taşıyor. Bu beklenen bir durum, düzeltilecek bir şey yok.",
  "Something on the way only carries {mtu} bytes. Larger packets are split or dropped, which some sites and games handle badly. Usually a VPN, a PPPoE line (1492), or a mobile network is the cause.":
    "Yol üzerindeki bir şey yalnızca {mtu} bayt taşıyor. Daha büyük paketler bölünüyor ya da düşürülüyor; bazı siteler ve oyunlar bunu iyi karşılamaz. Sebep genellikle bir VPN, bir PPPoE hattı (1492) ya da mobil ağdır.",
  "Largest packet": "En büyük paket",
  "Pings with \"don't fragment\" set, halving the gap between sizes that pass and sizes that don't. It takes about ten pings and needs a host that answers ping.":
    "\"Parçalama\" kapalı ping'ler gönderir ve geçen boyutla geçmeyen boyut arasındaki farkı her seferinde yarıya indirir. Yaklaşık on ping sürer ve ping'e yanıt veren bir sunucu gerektirir.",
  "{size} bytes reach {host} in one piece": "{host} sunucusuna tek parça halinde {size} bayt ulaşıyor",

  // screens/tests/PortsTest.tsx
  "DNS over TCP": "TCP üzerinden DNS",
  "DNS over TLS": "TLS üzerinden DNS",
  "Remote Desktop": "Uzak Masaüstü",
  "Screen Sharing": "Ekran Paylaşımı",
  "Steam games": "Steam oyunları",
  "Open ports": "Açık bağlantı noktaları",
  "Opens a TCP connection to each port and closes it at once. \"No answer\" usually means a firewall drops the attempt; UDP ports, which voice and many games use, can't be checked this way.":
    "Her bağlantı noktasına bir TCP bağlantısı açar ve hemen kapatır. \"Yanıt yok\" genellikle bir güvenlik duvarının denemeyi düşürdüğü anlamına gelir; sesli görüşmelerin ve birçok oyunun kullandığı UDP bağlantı noktaları bu yolla kontrol edilemez.",
  "Check": "Kontrol et",
  "Port": "Bağlantı noktası",
  "Another port": "Başka bir bağlantı noktası",
  "Add port": "Bağlantı noktası ekle",
  "Ports on {host}": "{host} üzerindeki bağlantı noktaları",
  "Open": "Açık",
  "Closed": "Kapalı",

  // screens/tests/QuickTests.tsx
  "Connection time": "Bağlantı süresi",
  "Opens a TCP connection to port 443 five times and times each. This is setup time, not ping.":
    "443 numaralı bağlantı noktasına beş kez TCP bağlantısı açar ve her birinin süresini ölçer. Bu ping değil, kurulum süresidir.",
  "Test": "Test et",
  "DNS lookup": "DNS sorgusu",
  "Asks this computer's resolver. A cached answer comes back fast; it shows that the name resolves.":
    "Bu bilgisayarın çözümleyicisine sorar. Önbellekteki bir yanıt hızlı gelir; adın çözümlendiğini gösterir.",
  "Look up": "Sorgula",
  "Couldn't find {host}: {error}": "{host} bulunamadı: {error}",
  "None of {sent} connections to {host} opened: {error}": "{host} sunucusuna yapılan {sent} bağlantının hiçbiri açılmadı: {error}",
  "average, {connected} of {sent} opened to {address}": "ortalama; {address} adresine {sent} bağlantıdan {connected} tanesi açıldı",
  "Each attempt, in order": "Sırasıyla her deneme",
  "Failed": "Başarısız",
  "Fastest": "En hızlı",
  "Slowest": "En yavaş",
  "{count} address in {time}": "{time} içinde {count} adres",
  "{count} addresses in {time}": "{time} içinde {count} adres",
  "Copy address": "Adresi kopyala",

  // screens/tests/RouteTest.tsx
  "Route": "Rota",
  "The load test is running. A trace can start when it ends.": "Yük testi çalışıyor. İzleme, test bitince başlayabilir.",
  "The routers on the way, and the delay each one adds. Routers often answer slowly or not at all while passing traffic quickly, so only delay that carries on to the end means something. It takes up to a minute.":
    "Yoldaki yönlendiriciler ve her birinin eklediği gecikme. Yönlendiriciler trafiği hızlı geçirirken bile yavaş yanıt verebilir ya da hiç vermeyebilir; bu yüzden yalnızca sona kadar süren gecikme anlamlıdır. Bir dakika kadar sürebilir.",
  "Trace": "Rotayı izle",
  "Route to {host}": "{host} rotası",
  "This computer": "Bu bilgisayar",
  "Tracing": "Rota izleniyor",
  "Delay starts here": "Gecikme burada başlıyor",

  // screens/tests/ThisConnection.tsx
  "Ethernet": "Ethernet",
  "Network": "Ağ",
  "Reading": "Okunuyor",
  "Read again": "Yeniden oku",
  "Netwend can't read the connection on this system yet.": "Netwend bu sistemde bağlantıyı henüz okuyamıyor.",
  "and IPv6": "ve IPv6",
  "Router": "Yönlendirici",
  "Address from": "Adresi veren",
  "DHCP at {server}": "DHCP sunucusu: {server}",
  "MTU": "MTU",
  "{size} bytes a packet on {kind}": "{kind} üzerinde paket başına {size} bayt",
  "Internet through": "İnternet bağlantısı",
  "A VPN tunnel": "Bir VPN tüneli",
  "The router didn't answer ping. macOS keeps apps off the local network until allowed: Turn Netwend on in System Settings, Privacy & Security, Local Network. Some routers also ignore ping.":
    "Yönlendirici ping'e yanıt vermedi. macOS, izin verilene kadar uygulamaları yerel ağdan uzak tutar: Sistem Ayarları > Gizlilik ve Güvenlik > Yerel Ağ bölümünde Netwend'i açın. Bazı yönlendiriciler de ping'i yok sayar.",
  "The router didn't answer ping: {error}": "Yönlendirici ping'e yanıt vermedi: {error}",
  "for {count} h": "{count} saat süreyle",
  "for {count} min": "{count} dakika süreyle",
  "no ping reply": "ping yanıtı yok",
  "{time} ±{jitter}, {received} of {sent} answered": "{time} ±{jitter}, {sent} denemeden {received} yanıt",
  "Seen from the internet": "İnternetten görünüm",
  "Public address": "Genel IP adresi",
  "Placed in": "Konum",
  "Cloudflare site": "Cloudflare noktası",
  "the data center that answered": "yanıt veren veri merkezi",
  "Through WARP": "WARP üzerinden",
  "Yes, websites see Cloudflare's address": "Evet, web siteleri Cloudflare'in adresini görüyor",
  "No, websites see your provider's address": "Hayır, web siteleri sağlayıcınızın adresini görüyor",
  "Asked of Cloudflare at 1.1.1.1, which sees only the request itself.":
    "1.1.1.1 adresindeki Cloudflare'e sorulur; Cloudflare yalnızca isteğin kendisini görür.",

  // trace.ts
  "Canceled after {count} hop.": "{count} atlamadan sonra iptal edildi.",
  "Canceled after {count} hops.": "{count} atlamadan sonra iptal edildi.",
  "No router answered for {count} hops in a row, so the trace stopped. WARP carries this computer's traffic in a tunnel, which hides the routers inside it; turn WARP off to see the route your provider takes.":
    "Art arda {count} atlama boyunca hiçbir yönlendirici yanıt vermediği için izleme durdu. WARP bu bilgisayarın trafiğini bir tünel içinde taşır ve tünelin içindeki yönlendiricileri gizler; sağlayıcınızın izlediği rotayı görmek için WARP'ı kapatın.",
  "No router answered for {count} hops in a row, so the trace stopped. Many networks drop these probes while passing ordinary traffic.":
    "Art arda {count} atlama boyunca hiçbir yönlendirici yanıt vermediği için izleme durdu. Birçok ağ sıradan trafiği iletirken bu yoklamaları düşürür.",
  "Reached {host} through WARP. The tunnel carries traffic to Cloudflare in one step, so the routers of your provider and Cloudflare's network don't show; turn WARP off to see them.":
    "{host} sunucusuna WARP üzerinden ulaşıldı. Tünel trafiği Cloudflare'e tek adımda taşıdığı için sağlayıcınızın ve Cloudflare ağının yönlendiricileri görünmez; onları görmek için WARP'ı kapatın.",
  "Reached {host} in {count} hop. Delay rises at the marked hop and stays up after it.":
    "{host} sunucusuna {count} atlamada ulaşıldı. Gecikme işaretli atlamada artıyor ve sonrasında yüksek kalıyor.",
  "Reached {host} in {count} hops. Delay rises at the marked hop and stays up after it.":
    "{host} sunucusuna {count} atlamada ulaşıldı. Gecikme işaretli atlamada artıyor ve sonrasında yüksek kalıyor.",
  "Reached {host} in {count} hop with no lasting jump in delay along the way.":
    "{host} sunucusuna {count} atlamada ulaşıldı; yol boyunca gecikmede kalıcı bir sıçrama yok.",
  "Reached {host} in {count} hops with no lasting jump in delay along the way.":
    "{host} sunucusuna {count} atlamada ulaşıldı; yol boyunca gecikmede kalıcı bir sıçrama yok.",
  "Didn't reach {host} within {count} hop. The host may not answer these probes even though it works.":
    "{host} sunucusuna {count} atlama içinde ulaşılamadı. Sunucu çalışıyor olsa bile bu yoklamalara yanıt vermiyor olabilir.",
  "Didn't reach {host} within {count} hops. The host may not answer these probes even though it works.":
    "{host} sunucusuna {count} atlama içinde ulaşılamadı. Sunucu çalışıyor olsa bile bu yoklamalara yanıt vermiyor olabilir.",
  "Direct connection": "Doğrudan bağlantı",
  "Through {route}": "{route} üzerinden",
  "Route to {host} ({address})": "{host} ({address}) rotası",
};
