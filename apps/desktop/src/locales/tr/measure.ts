/** Turkish for the measure screens, keyed by the English text. */
export const measure: Record<string, string> = {
  // Shared
  Direct: "Doğrudan",
  "Cloudflare WARP": "Cloudflare WARP",
  Measure: "Ölç",
  "Measure again": "Tekrar ölç",
  Measuring: "Ölçülüyor",
  "No answer": "Yanıt yok",
  Remove: "Kaldır",

  // Monitor
  Monitor: "İzleme",
  "Connection time, jitter, and loss to each host, measured once a second.":
    "Her sunucuya bağlantı süresi, jitter ve kayıp; saniyede bir ölçülür.",
  "Clear measurements": "Ölçümleri temizle",
  Pause: "Duraklat",
  Resume: "Devam et",
  Start: "Başlat",
  "Each sample opens a TCP connection to port 443: setup time, not ICMP ping. A lost sample is an attempt that failed or took over two seconds. Samples take this computer's own route: through WARP while a whole-computer WARP profile is on, directly otherwise. Summary numbers cover the last minute; nothing is stored after you quit.":
    "Her örnek 443 numaralı porta bir TCP bağlantısı açar: ölçülen, ICMP ping değil bağlantının kurulma süresidir. Kayıp örnek, başarısız olan ya da iki saniyeden uzun süren bir denemedir. Örnekler bu bilgisayarın kendi rotasını izler: tüm bilgisayar için bir WARP profili açıkken WARP üzerinden, değilse doğrudan. Özet değerler son bir dakikayı kapsar; uygulamadan çıktığınızda hiçbir şey saklanmaz.",
  "{host} over time": "{host} zaman içinde",
  Steady: "Kararlı",
  Uneven: "Dalgalı",
  Poor: "Zayıf",
  "No data": "Veri yok",
  lost: "kayıp",
  Average: "Ortalama",
  Min: "En az",
  Max: "En çok",
  "95th": "95. yüzdelik",
  "95 of 100 samples were this fast or faster": "100 örnekten 95'i bu kadar hızlı ya da daha hızlıydı",
  Jitter: "Jitter",
  "Average change between one sample and the next. Voice and games feel it before they feel latency.":
    "Bir örnekle sonraki arasındaki ortalama değişim. Sesli görüşmeler ve oyunlar bunu gecikmeden önce hisseder.",
  Loss: "Kayıp",
  "{lost} of {sent} samples in the last minute were lost": "Son bir dakikadaki {sent} örnekten {lost} tanesi kayboldu",
  "-2 min": "-2 dk",
  now: "şimdi",
  "Waiting for the first answer": "İlk yanıt bekleniyor",
  "Start to measure through your direct connection.": "Doğrudan bağlantınız üzerinden ölçmek için başlatın.",
  "Start to measure through {route}.": "{route} üzerinden ölçmek için başlatın.",
  Hosts: "Sunucular",
  Host: "Sunucu",
  "Add a host, such as a game server": "Bir sunucu ekleyin, örneğin bir oyun sunucusu",
  "Add a host": "Sunucu ekle",
  Add: "Ekle",
  "Remove {host}": "{host} sunucusunu kaldır",

  // Latency under load
  "Latency under load": "Yük altında gecikme",
  Idle: "Boşta",
  Download: "İndirme",
  Upload: "Yükleme",
  "Measuring idle": "Boşta ölçülüyor",
  "Measuring download": "İndirme ölçülüyor",
  "Measuring upload": "Yükleme ölçülüyor",
  "Games and calls stutter when the line is busy and the router queues too much: That's bufferbloat. This test times connections while idle, then while downloading and uploading as fast as the line allows. It takes about 25 seconds and moves test data, a few hundred megabytes on a fast line.":
    "Hat meşgulken router çok fazla paketi kuyruğa alırsa oyunlar ve görüşmeler takılır: Buna bufferbloat denir. Bu test bağlantı sürelerini önce boştayken, sonra hattın izin verdiği en yüksek hızda indirme ve yükleme yapılırken ölçer. Yaklaşık 25 saniye sürer ve test verisi aktarır; hızlı bir hatta bu birkaç yüz megabayt eder.",
  "Latency samples over the test": "Test boyunca gecikme örnekleri",
  "when busy": "meşgulken",
  "{rpm} round trips a minute": "dakikada {rpm} gidiş-dönüş",
  "Latency climbs a lot while the line is busy, so a download or an upload makes games and calls lag. The usual fix is on the router: Turn on Smart Queue Management (often called SQM, Smart QoS, fq_codel, or Cake). Without it, capping speed a little below the line's in the router's QoS settings helps.":
    "Hat meşgulken gecikme çok artıyor; bu yüzden bir indirme ya da yükleme oyunlarda ve görüşmelerde takılmaya yol açıyor. Çözüm genellikle router'dadır: Smart Queue Management'ı açın (çoğu zaman SQM, Smart QoS, fq_codel ya da Cake diye geçer). Bu yoksa router'ın QoS ayarlarında hızı hattın hızının biraz altında sınırlamak işe yarar.",
  "Latency rises a little under load. Most calls and games won't notice; competitive games might during big downloads.":
    "Gecikme yük altında biraz artıyor. Çoğu görüşme ve oyun bunu fark etmez; rekabetçi oyunlar büyük indirmeler sırasında fark edebilir.",
  "Latency barely moves when the line is busy: The router manages its queue well.":
    "Hat meşgulken gecikme neredeyse hiç değişmiyor: Router kuyruğunu iyi yönetiyor.",
  "Measured through {route}, which adds its own tunnel; turn it off to see your line itself.":
    "{route} üzerinden ölçüldü; bu kendi tünelini ekler. Hattınızın kendisini görmek için kapatın.",

  // Network
  Network: "Ağ",
  "What this computer's connection is made of, and what gets through it. Nothing here changes a setting.":
    "Bu bilgisayarın bağlantısının neyden oluştuğu ve içinden nelerin geçtiği. Buradaki hiçbir şey bir ayarı değiştirmez.",
  Reading: "Okunuyor",
  "Read again": "Tekrar oku",
  "Copy {label}": "{label} kopyala",
  "This connection": "Bu bağlantı",
  "Reading the connection works on macOS and Windows.": "Bağlantı bilgisi macOS ve Windows'ta okunabilir.",
  Connection: "Bağlantı",
  Address: "Adres",
  "and IPv6": "ve IPv6",
  Router: "Router",
  "Address from": "Adresi veren",
  "DHCP at": "DHCP sunucusu",
  "for {duration}": "{duration} süreyle",
  "{count} h": "{count} sa",
  "{count} min": "{count} dk",
  "DNS servers": "DNS sunucuları",
  "WARP's resolver": "WARP'ın çözümleyicisi",
  MTU: "MTU",
  "bytes a packet on {kind}": "{kind} üzerinde paket başına bayt",
  "Internet through": "İnternet bağlantısı",
  "A VPN tunnel": "Bir VPN tüneli",
  "The router didn't answer ping.": "Router ping'e yanıt vermedi.",
  "macOS keeps apps off the local network until allowed: Turn Netwend on in System Settings, Privacy & Security, Local Network. Some routers also ignore ping.":
    "macOS, izin verilene kadar uygulamaları yerel ağdan uzak tutar: Sistem Ayarları > Gizlilik ve Güvenlik > Yerel Ağ bölümünde Netwend'i açın. Bazı router'lar da ping'i yok sayar.",
  "no ping reply": "ping yanıtı yok",
  "{received} of {sent} answered": "{sent} denemeden {received} yanıt",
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
  "Largest packet": "En büyük paket",
  "Host to measure the path to": "Yolu ölçülecek sunucu",
  "bytes reach {host} in one piece": "bayt, {host} sunucusuna tek parça halinde ulaşıyor",
  "Full-size packets get through, as on an ordinary connection.": "Tam boyutlu paketler sıradan bir bağlantıdaki gibi geçiyor.",
  "The tunnel sets this: It wraps each packet in its own, so it carries {mtu} bytes at most. That's expected and nothing to fix.":
    "Bunu tünel belirliyor: Her paketi kendi paketinin içine sardığı için en fazla {mtu} bayt taşıyor. Bu beklenen bir durum, düzeltilecek bir şey yok.",
  "Something on the way only carries {mtu} bytes. Larger packets are split or dropped, which some sites and games handle badly. Usually a VPN, a PPPoE line (1492), or a mobile network is the cause.":
    "Yol üzerindeki bir şey yalnızca {mtu} bayt taşıyor. Daha büyük paketler bölünüyor ya da düşürülüyor; bazı siteler ve oyunlar bunu iyi karşılamaz. Sebep genellikle bir VPN, bir PPPoE hattı (1492) ya da mobil ağdır.",
  "Pings with \"don't fragment\" set, halving the gap between sizes that pass and sizes that don't. It takes about ten pings and needs a host that answers ping.":
    "\"Parçalama\" kapalı ping'ler gönderir ve geçen boyutla geçmeyen boyut arasındaki farkı her seferinde yarıya indirir. Yaklaşık on ping sürer ve ping'e yanıt veren bir sunucu gerektirir.",
  "Open ports": "Açık portlar",
  "Host to check ports on": "Portları kontrol edilecek sunucu",
  Checking: "Kontrol ediliyor",
  Check: "Kontrol et",
  Port: "Port",
  "Another port": "Başka bir port",
  "Add port": "Port ekle",
  "Ports on {host}": "{host} üzerindeki portlar",
  Open: "Açık",
  Closed: "Kapalı",
  "Opens a TCP connection to each port and closes it at once. \"No answer\" usually means a firewall drops the attempt; UDP ports, which voice and many games use, can't be checked this way.":
    "Her porta bir TCP bağlantısı açar ve hemen kapatır. \"Yanıt yok\" genellikle bir güvenlik duvarının denemeyi düşürdüğü anlamına gelir; sesli görüşmelerin ve birçok oyunun kullandığı UDP portları bu yolla kontrol edilemez.",
  HTTPS: "HTTPS",
  HTTP: "HTTP",
  SSH: "SSH",
  "DNS over TCP": "TCP üzerinden DNS",
  "DNS over TLS": "TLS üzerinden DNS",
  "Remote Desktop": "Uzak Masaüstü",
  "Screen Sharing": "Ekran Paylaşımı",
  Minecraft: "Minecraft",
  "Steam games": "Steam oyunları",

  // Route
  Route: "Rota",
  "The routers between this computer and a host, and the delay each one adds.":
    "Bu bilgisayar ile bir sunucu arasındaki router'lar ve her birinin eklediği gecikme.",
  "Host to trace": "Rotası çıkarılacak sunucu",
  Tracing: "İzleniyor",
  Trace: "İzle",
  "Route to {host}": "{host} rotası",
  "This computer": "Bu bilgisayar",
  "Direct connection": "Doğrudan bağlantı",
  "Through {route}": "{route} üzerinden",
  "Trace a host to see each router on the way and where delay builds up. It takes up to a minute.":
    "Yol üzerindeki her router'ı ve gecikmenin nerede biriktiğini görmek için bir sunucunun rotasını çıkarın. Bir dakikaya kadar sürebilir.",
  "Uses the system's traceroute with ICMP echo probes: three per hop, one second each, stopping after six silent hops in a row. Routers often answer probes slowly or not at all while passing traffic quickly, so only delay that carries on to the end means something.":
    "Sistemin traceroute aracını ICMP echo yoklamalarıyla kullanır: her atlamaya üç yoklama, her biri bir saniye; art arda altı sessiz atlamadan sonra durur. Router'lar trafiği hızla iletirken yoklamalara çoğu zaman yavaş yanıt verir ya da hiç vermez; bu yüzden yalnızca sona kadar süren gecikme bir anlam taşır.",
  "Copy address": "Adresi kopyala",
  "Delay starts here": "Gecikme burada başlıyor",
  "1 hop": "1 atlama",
  "{count} hops": "{count} atlama",
  "No router answered for {count} hops in a row, so the trace stopped. WARP carries this computer's traffic in a tunnel, which hides the routers inside it; turn WARP off to see the route your provider takes.":
    "Art arda {count} atlama boyunca hiçbir router yanıt vermediği için izleme durdu. WARP bu bilgisayarın trafiğini bir tünel içinde taşır ve tünelin içindeki router'ları gizler; sağlayıcınızın izlediği rotayı görmek için WARP'ı kapatın.",
  "No router answered for {count} hops in a row, so the trace stopped. Many networks drop these probes while passing ordinary traffic.":
    "Art arda {count} atlama boyunca hiçbir router yanıt vermediği için izleme durdu. Birçok ağ sıradan trafiği iletirken bu yoklamaları düşürür.",
  "Reached {host} through WARP. The tunnel carries traffic to Cloudflare in one step, so the routers of your provider and Cloudflare's network don't show; turn WARP off to see them.":
    "{host} sunucusuna WARP üzerinden ulaşıldı. Tünel trafiği Cloudflare'e tek adımda taşıdığı için sağlayıcınızın ve Cloudflare ağının router'ları görünmez; onları görmek için WARP'ı kapatın.",
  "Reached {host} in {count}. Delay rises at the marked hop and stays up after it.":
    "{host} sunucusuna {count} ile ulaşıldı. Gecikme işaretli atlamada artıyor ve sonrasında yüksek kalıyor.",
  "Reached {host} in {count} with no lasting jump in delay along the way.":
    "{host} sunucusuna {count} ile ulaşıldı; yol boyunca gecikmede kalıcı bir sıçrama yok.",
  "Didn't reach {host} within {count} hops. The host may not answer these probes even though it works.":
    "{host} sunucusuna {count} atlama içinde ulaşılamadı. Sunucu çalışıyor olsa bile bu yoklamalara yanıt vermiyor olabilir.",
};
