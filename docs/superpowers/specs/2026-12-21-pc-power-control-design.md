# PC power control from the deck device (design)

Date: 2026-12-21. From the owner: the phone or tablet should fully control the PC the app runs on:
power off, sleep and wake, all from the deck device. Decided with the owner on 2026-12-21: power
control is OFF by default, the PC window enables it per paired device, and a phone without the grant
sees a disabled power section with a plain hint.

## Goals

1. A paired phone or tablet with the grant can power off, sleep or restart the PC, each action behind
   a confirm sheet on the phone.
2. A sleeping PC can be woken from the phone, without anything running on the PC.
3. The PC's owner decides which devices may do any of this, per device, from the PC window.

## Decided by the owner

- Power control is off by default for every paired device. The paired-devices card on the PC gains a
  per-device "Power controls" toggle. While it is off, the phone's System page shows the power
  section disabled with a plain hint: "Turn on power controls for this phone on the PC to use them
  here."
- Actions: power off, sleep (suspend), restart. Wake is a separate path described below.

## Non-goals and anti-goals

- No scheduled power actions, no timed sleep.
- No unlock, no login-screen control, no forced restart of apps: the host asks the system, politely.
- No wake from the browser client (browsers cannot send the network packet a sleeping PC needs; the
  browser shows nothing new).
- No change to the approval gate for pairing itself; the power grant is a separate, later switch.

## The how

1. **Wire (additive, per the repo's frozen-wire rule, both ends plus tests plus docs together):**
   a new scope value `SCOPE_SYSTEM_POWER = 6`, a new `SystemPowerRequest` message
   (`action: POWER_OFF | SUSPEND | RESTART`) and its response, all with new field numbers. The host
   enforces the scope on every request exactly like the existing scopes.
2. **Grant storage and UI:** `SCOPE_SYSTEM_POWER` is itself the grant, one gate, no separate
   flag. The paired-devices card on the PC gains a per-device "Power controls" toggle that adds or
   removes scope 6 in that device's stored scope list, default off. Phones never request the scope
   at pairing (the approval card is unchanged); only the PC grants it, later. Revoking it closes
   that device's live connection at once, reusing the path device removal already uses, so a live
   session cannot keep powering the PC; a grant applies on the phone's next connect. Enforcement is
   the existing scope check on every request.
3. **Host execution:** Linux sleeps, powers off and restarts through logind over D-Bus (the zbus
   dependency is already in the tree, Linux-only). Windows uses the windows crate's shutdown and
   suspend APIs, which needs one more feature flag on that already-approved dependency (the same
   pattern as the earlier exceptions; recorded in AGENTS.md). The host refuses power actions in
   `--dev` mode, so tests and the dev host can never power anything off. Power failures are reported
   as short plain messages, never with system output.
4. **Phone UI:** the phone reads its granted scopes from the connect handshake it already
   receives, so no new signal is needed for the state. The System page gains a Power group (Power
   off, Sleep, Restart), each opening a confirm sheet ("Power off this PC?") before the request is
   sent, in the app's existing sheet pattern. The group enables itself from the granted scope list;
   without scope 6 it renders disabled with the hint above.
5. **Wake, the different path:** a sleeping PC cannot be asked to wake, so the phone sends a
   Wake-on-LAN packet itself, directly over the local network. The host exposes wake targets while
   it is awake, as additive info in the system stream: each network interface's MAC address and
   broadcast address. Linux reads them from `/sys/class/net`; Windows uses `GetAdaptersAddresses`
   (one more feature flag on the already-approved windows crate). The app remembers them in the
   paired host. The connect screen gains a "Wake this PC" button, shown for any paired host with
   stored wake targets, sending the magic packet (16 copies of the MAC) as UDP broadcast, port 9,
   three packets half a second apart. No browser equivalent. The PC cannot police its network while
   asleep, so the button is deliberately not gated by the power grant: the real switch for wake is
   the BIOS or UEFI setting, and the security doc says so plainly.

## Residuals, stated plainly

- Wake needs Wake-on-LAN enabled in the PC's BIOS or UEFI, and sometimes in the network driver
  settings. When it is off, the wake button does nothing and the app cannot tell; the setup guide
  says so, and the real behavior lands on the manual smoke list.
- Wake is unauthenticated at the network layer by nature: any device on the LAN can already send a
  magic packet, with or without this app. The button adds convenience, not exposure; the honest
  switch is the BIOS setting.
- Windows power behavior cannot be verified on this machine (no Windows here; Wine cannot test
  power APIs). The Windows path is type-checked only and lands on the smoke list.
- The dev-mode refusal means automated tests use a fake power backend (the same pattern as the
  usage adapters), so no test can ever touch the real system.

## Tests

- Host: unit tests for the scope gate, the dev-mode refusal, and the power action mapping against
  a fake backend; a loopback integration test pairing a fake device, granting the flag, and driving
  one action end to end; the request/response proto roundtrip.
- Android: JVM tests for the confirm-sheet rule, the disabled-section rule with the hint, and the
  wake packet builder (a pure function producing the magic packet bytes).
- Docs: `docs/security.md` threat model gains the power section (a stolen phone with the grant can
  power off the PC; revoking the grant and unpairing are the remedies), `docs/setup.md` gains the
  BIOS note, `docs/protocol.md` gains the new messages.

## Left to the builder

- The exact logind calls (`PowerOff`/`Suspend`/`Reboot` on `org.freedesktop.login1`) and the windows
  feature flag names, verified against the versions in the tree.
- The wake packet's exact repeat count and interval (about three packets, half a second apart).
- The confirm-sheet wording in the app's plain voice, matching the existing sheets.
