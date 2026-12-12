Any record type, or **All** at once (A/AAAA, MX, TXT, CNAME, NS, SOA, SRV, CAA, PTR, DS, DNSKEY) via the system resolver, Cloudflare, Google, Quad9 or the domain's authoritative server, or **Compare all** side by side to spot split DNS and stale caches.

Like every tab: the run bar (the main field first, **▶ Start** right after it, then **Type** and **Resolver**, which are the lookup itself, so DNS Lookup folds nothing under **Options**), a status row under it with what the run found on the left and **Copy** / **Save…** on the right, and a short explanation of what to do before the first run. Enter in the main field starts a run; Esc stops it.

The line under the toolbar says what the chosen resolver answers: **System** as apps see it (hosts file, suffixes), **Authoritative** from the zone's own nameserver (what's published, before any caching), **Compare** every resolver and the authoritative server side by side, flagging answers that differ, or a public resolver asked directly.

**WHOIS registration**, the other view at the top of the tab, is laid out the same way and shares the **Name or IP** box: **▶ Start** (Enter) asks IANA, then the registry it points to; **■ Stop** (Esc) lets go. The status row names what was looked up and the server that answered, with **Copy** / **Save…**; if the registry doesn't answer, IANA's entry is shown with an amber line saying why. It needs outbound TCP port 43.

**CSV columns** (Results → Export → CSV): lookup, source, type, value (Compare notes as type `note`). See [[Results]].

**Full scan** checks the site's own domain for split DNS by itself: its *Split DNS* row compares the domain, www, mail, autodiscover and its MX hosts between this network's DNS and a public resolver, and warns where the difference breaks something (a name missing inside, the bare domain pointing at the domain controllers, an old record in the internal zone). Compare all doesn't compare a private address's reverse name (`10.0.0.1` and the like) with public resolvers, which never know it; a note says so.
