/**
 * Turkish for the short messages and states the Rust side sends. Others it
 * sends (rarer, longer errors) are shown in English.
 */
export const backend: Record<string, string> = {
  "No answer in time": "Zamanında yanıt gelmedi",
  "Name not found": "Ad bulunamadı",
  "Could not connect": "Bağlanılamadı",
  "Connection was cut": "Bağlantı kesildi",
  "The server that answered isn't this site; DNS may send its name elsewhere":
    "Yanıt veren sunucu bu site değil; DNS bu adı başka bir yere yönlendiriyor olabilir",
  "No reply": "Yanıt yok",
  "Its name doesn't resolve on this network": "Adı bu ağda çözümlenmiyor",
  "The connection was refused": "Bağlantı reddedildi",
  "The connection was cut": "Bağlantı kesildi",
  "It couldn't be reached": "Ulaşılamadı",
  "the test stopped": "test durdu",
  Connected: "Bağlı",
  Disconnected: "Bağlı değil",
  Connecting: "Bağlanıyor",
  Disconnecting: "Bağlantı kesiliyor",
  "Not installed": "Kurulu değil",
  Network: "Ağ",
  "Enter your proxy's server first": "Önce proxy'nizin sunucusunu girin",
  "Paste your WireGuard configuration first": "Önce WireGuard yapılandırmanızı yapıştırın",
};
