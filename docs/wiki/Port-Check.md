Concurrent TCP connect scan — lists, ranges, presets (Common, Windows/AD, Web, Firewall/VPN, Mail, 1-1024) with service names. On Windows a port that times out gets one more try, so a lost packet isn't read as filtered. `U:` before a port or range makes it UDP (`443,U:500,U:4500`); UDP rows show as `500/udp`.

## VPN endpoints (UDP)

The **Firewall / VPN** preset adds UDP 500, 4500, 1194 and 51820. On those ports Port Check sends the first packet of that VPN's own handshake, reads the reply and stops (no login, no key), and the **Details** column says what came back:

| Port | Probe | Reads |
|---|---|---|
| UDP 500 / 4500 | IKEv2 IKE_SA_INIT (never IKEv1, never aggressive mode); 4500 with the NAT-T marker | *IKEv2 VPN answers* with the cipher it took, the DH group it wants instead, NO_PROPOSAL_CHOSEN or a cookie request; *only IKEv1* if it refused IKEv2 |
| UDP 1194 | OpenVPN hard reset | *OpenVPN answers, to anyone*: no tls-auth or tls-crypt. With either it stays silent |
| UDP 51820 | One byte | WireGuard never answers without a valid key: only *closed* tells you anything |

**closed** is an ICMP port unreachable (nothing listens); **no answer** is silence (open and ignoring you, or filtered: UDP can't tell). Each UDP port gets two tries. The VPN ports are always listed, closed or not. The far firewall logs the IKE probe as an unfinished negotiation.

Like every tab: the run bar (the main field first, **▶ Start** right after it), the other settings folded under **Options** with their values shown as chips, a status row under it with what the run found on the left and **Copy** / **Save…** on the right, and a short explanation of what to do before the first run. Enter in the main field starts a run; Esc stops it. **Ports** and **Presets ▾** sit on the Host row after **▶ Start** when the window has room (1100 points and up), else on a row of their own. The **Certificates** chip reads *no certificates* when it's off. With nothing open, the table offers **Show closed/filtered**. A check started from elsewhere (Full scan, a card, **Run again**) checks **Common** and leaves the Ports box as typed; the status row ends with *· Common ports* to say so.

## Scan speed

Port Check and Subnet Sweep have a **Speed** preset. Threads only cap how many probes are in flight; the **rate** (probes started per second, evenly spaced) is what stops a scan from bursting against hosts that answer fast.

| Preset | Rate | In flight | 1-1024 ports | /24 sweep |
|---|---|---|---|---|
| Gentle | 10/s | 4 | ~1m 43s | ~26 s |
| Normal (default) | 50/s | 16 | ~21 s | ~5 s |
| Fast | 500/s | 64 | ~2 s | <1 s |
| Unthrottled | none | 256 | tens of ms | tens of ms |

Any TCP connect or ICMP sweep is a scan by definition; throttling reduces noise and load but won't make it invisible to IDS/EDR. For sanctioned use, exclude the tool or the source host in the security stack.

**CSV columns** (Results → Export → CSV): host, ip, port, state, service, rtt_ms, error, tls_status, tls_issued_to, tls_issued_by, tls_expires, detail (closed/filtered included; a UDP port reads `500/udp`, its detail is the Details text). See [[Results]].
