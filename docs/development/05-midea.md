# 5. Integrate Midea and Hualing appliances

The owner selected Midea and Hualing air conditioners, dishwashers, and refrigerators as the first real-device scope. The primary journey uses appliances already bound in Midea Meiju: authorize that account inside HomeVerb, automatically retrieve its accessible devices, and read/control supported capabilities through Midea's cloud at home or away. HomeVerb has no account of its own. Re-pairing, manual IP/Token entry, and a home gateway are not prerequisites.

Daily cloud control is required in the first real integration. LAN is an additional route for the same physical devices, not a substitute for cloud control. A mainland account and six exact cloud model/family pairs have been observed. Firmware, app-version and model-specific physical acceptance remain incomplete. This guide reflects implementation through October 16, 2026; no model is physically verified.

The native read protocols are implemented in [homeverb-midea](../../crates/midea/src/lib.rs): account-scoped home/appliance retrieval, code/data validation, deduplication, partial inventory failure, and bounded cloud-state decoding for the three selected families. The inventory/state decoders use an injected read transport and synthetic responses with the inspected wire fields. Native password login, signing, session-key decoding and restricted HTTPS are now implemented under ADR-0022 and tested against fictional responses and a local TLS server. One real mainland account has passed the read-only login/inventory probe below; the exact-model read-only Core adapter is available through `core-inspect` and native startup selection. The current [native API 1.22.0](../native-ui-contract.md) provides protected connection, account management and explicit refresh/recovery. Android storage has synthetic JVM and isolated emulator evidence; Flutter input, physical phone acceptance and signed iPhone credential acceptance remain pending. See [ADR-0020](../adr/0020-midea-cloud-inventory.md) and [ADR-0023](../adr/0023-meiju-cloud-state-evidence.md).

The native account vault now persists random local references, composes Linux secure storage, and coordinates session read/update work through account leases. Meiju's private account payload also preserves appliance-to-local-ID bindings with the session. Interrupted or uncertain updates remain pending until trusted validation and recovery. Native API 1.7 provides an explicit [recovery and retrieval flow](../native-ui-contract.md#recover-interrupted-account-storage) that validates saved material without another login. The explicit native connection coordinator now uses this storage and the admitted login client; real account identity and session validity still require live acceptance. See [ADR-0021](../adr/0021-persistent-account-vault.md), [ADR-0024](../adr/0024-meiju-private-device-bindings.md) and the [credential integration guide](04-add-adapter.md#integrate-native-credentials).

The implemented experimental controls include an explicitly opted-in AC `power.set` path and
[preview-first control probe](07-meiju-control.md). Its Core grants and TLS send
progress are synthetic-tested. Native API 1.9 also adds independent vendor fan controls with exact-device/code grants.
API 1.12 adds protected-profile AC temperature control; API 1.12.1 also uses that
profile's selected temperature wire shape on explicit reads.
API 1.14 adds reviewed profile-scoped dishwasher starts through exact native grants
and trusted confirmation. Remaining dishwasher mappings, refrigerator writes
and physical acceptance remain pending. API 1.15 adds independent
reviewed dishwasher pause/resume/cancel grants and trusted confirmation; it does
not expand unknown-product admission or enable refrigerator writes.

The October 18 [App command-preparation phase](../adr/0071-app-dishwasher-command-preparation.md)
connects these dishwasher actions to foreground device opening, explicit argument
buttons and the separately confirmed native command path. Fictional Flutter/native
tests cover this integration; physical acceptance remains pending. The subsequent
[command research](12-appliance-command-evidence.md) records the exact cloud send
and protocol lookup paths plus additional refrigerator encoder comparisons.

API 1.16 adds [read-only control-option inspection](../native-ui-contract.md#inspect-control-options-before-permission-api-116)
from saved protected model/profile evidence. Flutter can build the exact consent
form before supplying startup grants. Inspection never enables controls, refreshes
accounts or replaces descriptors; execution and physical acceptance remain separate.

## Reuse the community protocol work

The Home Assistant integration [Midea Auto Cloud][cloud-integration] demonstrates account-device enumeration and daily cloud control, and lists the `AC`, `E1`, and `CA` families. Its root license is Apache-2.0. The integration [Midea AC LAN][ha] lists Midea and Wahin/Hualing among its brands and includes all three requested families. [midea-local][library] is the Python LAN protocol library extracted from that project; both LAN repositories carry the MIT license. Preserve applicable license notices and attribution when adapting code, including Apache-2.0 modification/NOTICE requirements where applicable. HomeVerb uses [Apache-2.0](../../LICENSE); the existing integration is included in the owner-requested source preparation, without claiming official vendor endorsement.

Pinned sources inspected:

- `midea_auto_cloud`: `ce0c4b88224def0f6b53714312c19f71aa9c2a50`.
- `midea-local`: `ef28169926914d15f40fe521b9cc3d3c2f553c59`.
- `midea_ac_lan`: `7c5231ca0588d364aa30e3bb2b887b37d4359719`.

The projects have separate histories and cloud/LAN paths. Check their feature sets independently; a working upstream feature is not a HomeVerb implementation or a model-wide guarantee.

| Family | Protocol evidence | Initial HomeVerb target | Limits of the evidence |
|---|---|---|---|
| Air conditioner | `0xAC`; cloud integration family list, [HA feature guide][ac-guide], and [library messages][ac-source] | Cloud reads of power, mode, and available temperatures, then supported settings with read-back verification | Multiple message variants and model-specific capabilities exist. Do not apply one model's ranges or state format to every unit |
| Dishwasher | `0xE1`; cloud integration family list, [HA feature guide][e1-guide], and [library device implementation][e1-source] | Cloud operation status, remaining time, door state, and supported warnings; controls only with exact protocol and permission evidence | The LAN public setter handles power, child lock, and storage. A `MessageWork` class or cloud family listing alone does not prove a usable start-cycle flow. Sink dishwashers also appear as a separate `0x34` family |
| Refrigerator | `0xCA`; [cloud mapping][ca-cloud-source], [HA feature guide][ca-guide], and [LAN implementation][ca-source] | Cloud compartment temperatures and supported settings, with separate component capabilities | The cloud mapping declares refrigerator/freezer target temperatures. The LAN `MideaCADevice.set_attribute` is empty at the inspected revision; this limits that LAN path, not the cloud scope. Neither source verifies the owner's models or universal ranges |

Select the adapter and message variant using protocol evidence. The same implementation can serve Midea or Hualing devices using the same protocol, but a brand label is insufficient evidence. Midea and Hualing using one protocol family do not satisfy the separate two-protocol release gate.

## Refrigerator write evidence

Reviewed on October 16, 2026. `BCD-600WUFIPZM(E)` remains read-only in HomeVerb.
The [official product page](https://www.midea.cn/detail/index?itemid=10000000004006921296985)
links the [manufacturer manual](https://dsdcp.smartmidea.net/mcsp/prod/20250825/ef3a35a69dac4982bfad119f0b8150d2.pdf),
document `16131000031244`, drawing `SMS-2810`. Its cover names the exact model
alongside `BCD-600WUFGPZM`; distinguish their model-specific instructions.

| Evidence | Established fact | Remaining gap |
|---|---|---|
| Manual, printed pages 12-13 (PDF page 9) | Ordinary fridge targets are 2-8 Celsius; ordinary freezer targets are -24 to -16 Celsius. Quick-cool/quick-freeze are separate modes | The temperature paragraph does not establish a wire step or cloud encoding |
| Manual, printed pages 14-15 (PDF page 10) | The selected model uses Meiju to activate deep cooling | No reviewed wire-field correspondence to a deep-cooling action |
| Pinned [CA mapping][ca-cloud-source] | Only a family default; generic fridge range -10 to 10 and freezer range -30 to -10, with half-degree precision metadata | No exact-model/product override; these defaults must not become this model's writable contract |
| Pinned [device control implementation][cloud-device-source] | Setters copy 16 centralized fields from retained attributes, overlay requested changes and supply status to the encoder | No evidence that a one-field command preserves other settings, or that copied cloud state is current |

The centralized fields cover eight modes (`freezing_mode`, `intelligent_mode`,
`energy_saving_mode`, `holiday_mode`, `moisturize_mode`, `preservation_mode`,
`acme_freezing_mode`, `variable_mode`), four power fields (`storage_power`,
`freezing_power`, `left_flexzone_power`, `right_flexzone_power`) and the matching
four temperature fields. This list is protocol research, not a declaration that
all those zones or modes exist on the selected model. Similar names do not prove
that a manual mode equals a particular wire field.

Two public CA Lua serializers in the pinned LAN repository provide additional
encoding evidence: [310A1792][ca-lua-1792] and [310A1586][ca-lua-1586]. Both apply
`status` before `control` to mutable fields initialized to zero, then serialize
mode, temperature and power bytes together. Their packed mode byte also includes
`storage_mode`; the centralized cloud-field list alone is not a complete
preservation contract. The source initializes `hexLength` to zero, overriding
the apparent local fallback of 119; an established message length is another
required input. No reviewed evidence associates either file with the selected
model or its protected product selector.

An offline comparison ran six integer-only cases per unchanged serializer, each
in a fresh Lua 5.4 state, with an integer-only bit shim, a fixture-table JSON stub
and explicit synthetic `hex_length: 119`. The synthetic status set all eight
packed mode flags on, all four compartment powers off, fridge 4 and freezer -18.
The following bytes are zero-based body offsets 1, 2 and 6, in hexadecimal:

| Control and supplied status | Mode byte | Temperature byte | Power byte |
|---|---|---|---|
| Length only, synthetic status | `ff` | `64` | `1d` |
| Fridge 5 plus length, no status | `00` | `05` | `00` |
| Fridge 5 plus length, synthetic status | `ff` | `65` | `1d` |
| Fridge 5 plus length, only freezer -18 in status | `00` | `65` | `00` |

Both serializers also emitted temperature bytes `c2` and `48` for integer
fridge/freezer pairs 2/-24 and 8/-16 with the synthetic status. All twelve cases
passed packet length/checksum and selected-byte assertions. This establishes
omitted-setting differences in these public serializers, not valid appliance
mode combinations, live preservation or the provider runtime's fractional
conversion. A supplied status overlay does not prove that status is complete or
current; reused Lua state adds another dependency. The 310A1792 source also
changes temperature interpretation under `colmo_cool_freeze_mode`. Do not infer
an exact-model step or writable contract from these integer vectors.

A follow-up inspection on October 16 also checked the latest refrigerator-path
commits exposed by the public repositories. The [cloud CA file](https://github.com/sususweet/midea_auto_cloud/blob/72ef689f4f41747f2a110c6bd3062cd096276149/custom_components/midea_auto_cloud/device_mapping/T0xCA.py) is identical to the pinned file and has
only a `default` mapping. The [LAN CA setter](https://github.com/midea-lan/midea-local/blob/d2e31e44885f81fe82b8d80878fe8b46449abe37/midealocal/devices/ca/__init__.py) still contains only its docstring.
Neither revision supplies the missing exact-model write evidence.

The write gate is **blocked: exact-model encoder preservation and temperature
step are unproven**. Continue with public model/codec evidence; do not derive
control defaults from the manual, enable the generic family mapping, or copy
stale cloud observations into writes. Before adding an action, establish the
protected product selector, exact input domain and behavior of omitted settings,
then add positive/negative offline fixtures. Physical preservation and off-LAN
acceptance require a separately authorized test. No account or appliance access
was performed for this review.

Existing temperature observations must remain visible even outside ordinary
setpoint bounds. The manual does not justify narrowing readable properties,
clamping values, manufacturing mode observations or adding UI sliders. The
[native handoff](../native-ui-contract.md#refrigerator-read-only-presentation)
describes the currently available experience.

## Account authorization and automatic device retrieval

The inspected [Meiju cloud client][meiju-cloud-source] supplies the following source evidence. These are community implementations of app-facing APIs, not proof of official public-client admission or stable public API contracts.

| Operation | Meiju path used by the inspected source | HomeVerb requirement |
|---|---|---|
| List accessible homes | `/v1/homegroup/list/get` | Use the authorized account and region; do not assume one home |
| List bound appliances | `/v1/appliance/home/list/get` | Traverse returned homes/rooms/appliances, retain account scope, and deduplicate by strong identity evidence |
| Query state | `/mjl/v1/device/status/lua/get` | Preserve cloud provenance and evidence age; a new HTTP response can contain old appliance state |
| Send control | `/mjl/v1/device/lua/control` | Map only supported commands; distinguish transport outcome, provider acceptance, and verified device evidence |

The user starts a foreground Connect Platform flow that explains account access and automatic device retrieval. After secure authorization, enumerate the account's accessible devices within a bounded operation and automatically add supported device cards. Do not require a second Find Devices action or per-device selection for this journey. Unsupported returned appliances remain visible with an explanation and no invented controls. A failed or partial enumeration is distinct from an empty account; keep authorization success separate and offer an explicit retry without forcing another login.

Repeated retrieval and reauthorization preserve local IDs, aliases, rooms, favorites, and established connection bindings. New devices start Unassigned. Vendor homes/rooms provide discovery context; they do not overwrite local organization. Ambiguous matches and changes to an existing account/route binding need the explicit identity-resolution flow under [ADR-0013](../adr/0013-preserve-device-connection-identity.md). Partial lists must not silently remove existing devices. This authorization-triggered retrieval does not introduce page-open scans, background synchronization, or periodic polling.

The cloud sources include distinct Meiju and SmartHome login paths and app-specific signing material. Review their meaning and permitted native-client use before enabling login. An upstream hardcoded constant is not proof of public-client authorization. Only the pinned public Meiju app-compatibility constants are admitted under the owner-approved ADR-0022 exception. Do not copy default appliance keys, user credentials, or confidential developer secrets into HomeVerb. Account persistence and refresh use opaque references, system secret stores, and on-demand refresh coordination. Never ask for credentials in chat, command arguments, or ordinary diagnostic output.

The October 15 authentication review found that the official v3 token endpoint requires a developer secret; the Android SDK guide describes obtaining tokens through a third-party server. Those documented paths do not establish the required independent native flow. The community app-facing login uses shared app signing and decoding material. [ADR-0022](../adr/0022-meiju-community-cloud-admission.md) records the primary sources and the narrowly scoped community-protocol exception explicitly approved by the owner on October 15, 2026. Protocol implementation may now proceed; real account and model acceptance remain separate checks. Approval alone did not implement login; the separately tested native login and connection stages below now supply the implementation.

## Native login and restricted HTTPS

`LoginCredentials` consumes protected native account/password bytes. The pinned
community flow uses ASCII input; unsupported, empty or oversized inputs fail before
network access with `MIDEA_LOGIN_INPUT_UNSUPPORTED`. `login` performs exactly one
login-ID request and one password request under the same Operation. Rejection,
additional challenges, cancellation or timeout never trigger automatic login or
replay. Passwords and account spellings are not part of the stored session.

`MeijuSession` holds the access token, decoded session key and protected identity.
API 1.25 uses `meiju.iot-user-id.v1:<iotUserId>` from a successful HTTPS login when
available. Inner session version 3 also retains the returned login-ID alias for
exact legacy-alias migration. Versions 1 and 2 remain readable; missing canonical
identity retains legacy login-ID behavior. A saved canonical subject can never
fall back to a changed or missing UID. Encoding is private credential persistence,
not a public JSON DTO. SQLite remains unchanged. Outer protected payload version
4 now supports remembered sign-in under [ADR-0076](../adr/0076-protected-account-auto-login.md);
the inner session format is unchanged.

On October 18, an owner-operated diagnostic login emitted only these fixed markers:
`selected_account`, `protected_binding_validated`, `login_succeeded`,
`subject_differs`, `client_identifier_matches`. This establishes successful fresh
provider login followed by refusal of a changed login-ID subject, despite matching
login-derived client identifiers. It does not prove why the provider ID changed or
that client-identifier equality alone establishes identity. No credential or raw
identifier values were captured. The old stored session and bindings were intact.

Static inspection of the pinned official APK 11.7.10.6 distinguishes
`LoginIdRspData.loginId` from `LoginRspData.iotUserId` and `userInfo`.
`LoginManager.onUserLoginInternal` uses the latter fields when saving user info
and publishing login state; `toDataUser` projects both `getUid()` and
`getIotUserId()`. The reproducible `login_identity_structure` assertions in
[the APK inspector](../../scripts/inspect_meiju_android_protocol.py) record only
field/call names. They do not establish identifier stability or a link from an
expired legacy login-ID binding to a fresh UID. Existing sessions did not retain
those additional user identifiers. Changing the subject prefix, matching a login
spelling/device list, or deleting/recreating the account would not supply the
missing provider identity proof. [ADR-0073](../adr/0073-meiju-account-identity-recovery.md)
therefore provides explicit user-confirmed legacy recovery with complete matching
inventory, unchanged protected bytes, duplicate-subject refusal and a sealed old
host. Matching inventory only constrains the restoration scope; the trusted owner
must confirm it is the same account. Ordinary login never relaxes the identity
check. Synthetic checks pass; live restoration remains pending.

For an owner-directed Android investigation, building native Core with
`HOMEVERB_AUTH_TRACE=1` enables the local `HomeVerbAuthTrace` Android log tag.
Ordinary builds omit its output. Its closed enum accepts no caller text and
emits only selected-account/protected-validation/login/persistence/inventory
stages, exact versus ASCII-case-only subject comparison, and matching/differing
or absent legacy client identifiers. It emits no raw identifiers, lengths,
hashes, credentials, response bodies or device details. Client-identifier
comparison is diagnostic only: it is derived from login spelling and cannot
prove account identity. Even a case-only subject difference remains rejected.
Inventory success marks a returned result, not necessarily complete membership.
The probe adds no requests, retry, storage operation or authority. Capture only
this tag for one explicit user login; remove the opt-in in a normal rebuild after
the investigation. This is local diagnostic evidence, not uploaded telemetry.

The recovery probe additionally marks legacy eligibility, saved membership,
canonical-identity availability, login-input comparison, inventory completeness,
count/identity/model/profile conflicts, preview readiness and confirmed persistence.
Login-response inspection reports only presence/absence of the known root
`iotUserId` and `uid` fields and the same fields under `userInfo`. It discards
their values while parsing; an unavailable shape is diagnostic only. Presence
does not validate a field's type or authorize using it as an account subject.
No alternate identity field is automatically substituted. These markers are
needed because the normal public `ACCOUNT_IDENTITY_CONFLICT` deliberately does
not disclose private comparison data. Old markers from a different process or
earlier APK do not establish which recovery check failed in the current attempt.
The same native opt-in covers host confirmation lookup/expiry/sealing. An explicit
Flutter `--dart-define=HOMEVERB_AUTH_TRACE=true` adds fixed
`HomeVerbRecoveryTrace` markers for preview ownership, expiry and native dispatch;
it never prints exception contents. Capture only that prefix from the Flutter
tag and `HomeVerbAuthTrace`, and omit both opt-ins in a normal rebuild.

`MeijuHttps` admits only `https://mp-prod.smartmidea.net` and the five reviewed login,
home, appliance and state endpoints. It exposes no configurable URL, proxy, region
reroute, certificate bypass, control endpoint or executable download. TLS uses
WebPKI roots; redirects and retries are disabled. The transport shares its HTTPS client with idle socket pooling disabled. Each call
enforces a twelve-second read timeout and a 1 MiB streaming limit within the
original cancellation scope and total deadline. DNS/OS resolution and transient HTTP/TLS buffer copies
remain library/platform responsibilities; no guarantee of complete memory erasure
or preemptible system resolution is made. Provider errors and bodies never enter
public diagnostics.

The public compatibility material and codec are attributed in
[third-party notices](../../third-party/midea-auto-cloud/NOTICE.md), including the
upstream Apache-2.0 license. Independent Python hashlib/HMAC and OpenSSL synthetic
vectors test the port. Local TLS tests cover exact request bytes, sensitive headers,
redirect/retry refusal, certificate validation, oversized/truncated responses and
socket closure on cancellation/deadline. These tests neither contact Meiju nor
establish account, regional, mobile or physical-device support.

## Explicit connection and automatic retrieval

`connect(vault, transport, credentials, existing_account, label, operation)` acquires
a profile registration lock and checks secure-store access before login. With no
explicit account it compares protected subjects in the same provider/region and
reuses a unique exact match. An explicit account retains its lease through login
and refuses a changed subject. Without an explicit account ID, unconfirmed accounts fail before login. An explicitly
selected pending account may use fresh same-subject login under [ADR-0031](../adr/0031-pending-account-reauthorization.md),
after validating its protected identity/bindings and retaining the exact bytes for
a post-login comparison. No reset, deletion or duplicate-account fallback is attempted.

Successful login stores the session and then immediately retrieves/binds the
inventory. `ConnectReport` separates account persistence from `retrieval`, which may
be failed or partial. `MeijuAccount::retrieve` supports a later explicit retry with
the saved session, checks the encoded subject against the protected account and
retains the original account lease. Neither operation registers capabilities,
publishes Core cards, deduplicates appliances across accounts or authorizes writes.
The original coordinator remains a Rust call; the additive native 1.2 account entry points are described in the [Flutter contract](../native-ui-contract.md#account-connection-and-refresh).

The [local read-only probe](06-meiju-probe.md) exposes this flow to an interactive
Linux terminal with hidden input and no credential arguments. Its output contains
only local account references, family counts and fixed outcomes.

On October 15, 2026, the owner ran the hidden-input connect flow and reported a
stored session with complete retrieval: four air conditioners, one dishwasher,
one refrigerator, no other families and zero failed homes. A subsequent independent
probe process was executed against that exact local account with `refresh`; it
returned the same six-device counts and stored account reference without another
login. This establishes one real-account persisted-session inventory path on Linux.
Account names, local IDs, appliance identifiers and credentials are omitted here.

The subsequent explicit `inspect` probe returned mapped state for all six devices.
Four ACs supplied power, current/target temperature, vendor mode and wind-speed
code. The refrigerator supplied power and current/target temperature for both
compartments. The dishwasher supplied all eight currently mapped vendor fields.
No source observation timestamp was established; every projected value remained
stale. See the exact [cloud-read evidence](../compatibility.md#observed-cloud-read-models).

This evidence does not establish complete model/firmware support, physical state/control,
relogin subject stability, phone packaging or operation away from the home network.
Device binding/preference preservation remains covered by the synthetic suite;
real reauthorization and off-LAN acceptance remain to be recorded.

## Native account identity and device persistence

`MeijuAccount` owns an AccountVault lease for one bounded operation. After admitted native authentication validates an account subject and session, `create(vault, region, label, subject, session, operation)` reserves a fresh local account and stores a private version-3 payload. For an existing account, acquire its lease and use `open`; it never initializes or resets an absent/corrupt map. `record()` exposes local metadata, and `session(operation)` returns protected native bytes. These remain low-level Rust calls; the native UI exposes reviewed projections and operations through API 1.2 without returning private payloads.

The opaque subject must come from reviewed provider evidence, not a nickname or mutable login spelling. The native login flow below binds a successful password proof to the exact server-issued login ID; the storage layer itself does not infer a provider field. `replace_session` requires that exact subject and keeps the bindings. A mismatch returns `ACCOUNT_IDENTITY_CONFLICT` without changing stored state. Neither opening a payload nor matching the subject proves live authorization.

After retrieval, `bind_inventory` validates the inventory's credential reference and complete identity evidence before saving. It returns local device, cloud-connection and identity-reference UUIDs in inventory order only after confirmed persistence. Reuse those IDs when building descriptors. `resolve_device` returns a private appliance ID only for a device bound to that leased account. Keep the same lease for the future signed transport; do not acquire a second lease inside a request.

Repeated inventories preserve IDs. Missing entries never remove mappings, including after a complete empty list. Names, vendor rooms and online hints do not affect identity. Known family/model conflicts reject the whole update; an absent model can become known. Unknown families receive bindings without gaining capabilities. Unchanged identities and membership require no secret-store write. This storage helper does not publish Core descriptors. The read-only adapter checks protected current and historical bindings across accounts before publishing; ambiguity fails without silently merging devices.

The protected payload contains the immutable local account binding, subject/session bytes and private appliance map.
Under [ADR-0040](../adr/0040-protected-meiju-product-profiles.md), each binding may
also retain private `sn8`, `modelNumber` (as canonical `subtype`) and `category`
evidence from the existing inventory request. These inform later reviewed mapping
selection; they are not public descriptors or permission to use a family default.
Missing fields preserve known evidence; conflicting known fields reject the whole
binding update. Invalid fields invalidate that home's response. The full serial
number, downloaded Lua and plugins are neither used nor retained. Versions 1 and 2
open without writes; the next explicit protected mutation writes version 3, which
old binaries cannot reopen. Do not reset an account to downgrade.

Limits are 1 MiB total, 1024 subject bytes, 65536 session bytes, 4096 bindings, and 256 UTF-8 bytes per model. The system secret store protects the payload; SQLite contains no provider identifiers or session data. Debug/errors are redacted. Pending writes need exact-byte recovery through the vault before `open` can succeed; never retry by resetting or recreating the account. Tests use synthetic secrets and real SQLite, including unchanged local preferences after descriptor rediscovery. The Linux connect/refresh probe has exercised real account persistence; reauthorization and phone support remain pending.

For a Core adapter's default state read, use `read_bound_state(transport, device, component, connection, clock, operation)` on the leased account. It checks the exact local device and full cloud connection against the protected map, known model evidence, confirmed membership in the last complete inventory, and the requested component before issuing one request. The private appliance target comes from the map, not from UI arguments. Use an operation-scoped transport that already resolves the correct session under this lease; do not reacquire the account lock inside the transport. This helper does not discover capabilities or turn read properties into actions.

Core must admit the model's descriptor before using this path and validate all resulting observations before caching. The test-only adapter supplies fictional read-only descriptors for AC/E1/CA; it does not register real models. Undeclared fields fail Core validation, malformed fields fail decoding, and both preserve the previous cache. Cached reads remain local even when the secret store is unavailable. Cancellation or expiry drops the pending read and releases its lease when the adapter operation exits. AccountLock now requires Send + Sync so these immutable account reads satisfy Core's existing Send future contract. See [ADR-0025](../adr/0025-bound-meiju-core-reads.md).

## Model-scoped read-only Core adapter

`MeijuAdapter::new(vault, transport, clock)` performs no I/O. Explicit Core discovery
loads saved mainland Meiju accounts, retrieves complete inventories, and publishes
read-only descriptors for the six exact [observed model/family pairs](../compatibility.md#observed-cloud-read-models).
Unknown or mismatched models remain visible with unsupported status and an empty
`vendor.midea.inventory` capability. Brand is unknown until there is evidence;
names do not select semantics. AC mode/fan codes and all dishwasher fields remain
vendor properties. Refrigerator fridge/freezer components share one device ID.
There are no actions, writable properties, inferred enums or temperature limits.

Discovery holds the profile registration lock and all selected account leases
through retrieval and identity comparison. Current plus historical private bindings
must be unique across accounts. Conflicts return `DEVICE_IDENTITY_CONFLICT` without
merging. Any incomplete inventory returns `MIDEA_INVENTORY_PARTIAL` before the
adapter returns descriptors; Core keeps existing cards/preferences/cache. Private
bindings saved before an error remain stable, not rolled back. Complete empty
inventory also does not remove existing cards, but blocks live access to their
protected bindings under [ADR-0035](../adr/0035-meiju-inventory-membership.md). Cross-account reconciliation and
explicit retirement remain future work.

Reads check the exact admitted model/family against protected evidence and then
use the full bound connection/component validation above. Core validates and saves
the complete snapshot; failed responses preserve the previous cache. Every value
remains stale because provider observation time is unproven. Cached reads, local
cards and descriptions do not need credentials or network work. All operations
retain the caller's deadline and cancellation token; there is no login, refresh or
polling while idle.

The [core-inspect probe](06-meiju-probe.md#publish-read-only-cards-and-inspect-through-core)
exercised the production adapter on October 15, 2026: six real cards and seven Core
component reads succeeded with zero failures. No controls were sent. Unit/integration
tests separately cover exact and unsupported models, forged admission, partial and
empty retrieval, historical cross-account conflicts, preserved preferences/cache,
secure-store unavailability, cancellation/deadlines and lease release. The current native UI API 1.14.1 retains explicit Meiju startup and the Mock default,
with 31 JSON methods and SQLite schema 4. See the [Flutter handoff](../native-ui-contract.md#real-meiju-read-only-startup)
for current callable contracts; the original read-only probe is not evidence for
subsequently added controls.

## Daily cloud control and the additional LAN route

HomeVerb connects directly to Midea's servers for cloud reads and writes; the appliance must remain reachable through that vendor service. The phone can be on mobile data or another external network. No HA installation, home computer, NAS, project backend, VPN, LAN scan, or local-network permission is required for this cloud journey. The admitted mainland native authentication path is implemented under ADR-0022; provider changes, other regions and real reauthorization remain separate acceptance conditions.

The [LAN setup documentation][ha] describes cloud onboarding to retrieve Token/Key material, followed by local operation. The [library connection code][device-source] uses a token/key handshake for V3; its V2 path does not invoke that handshake. Discovery, transport version, and appliance-message version are separate concerns. LAN-only credential import may support a separate local workflow; it does not satisfy the required account/cloud journey.

Use one physical Device with cloud and, when established safely, LAN connections. Preserve existing [routing rules](../routing-and-execution.md): explicit cloud works independently of LAN, explicit LAN never falls back, and Auto chooses a permitted action-supported route with LAN preferred when available. Never race writes or replay a possibly-sent write on another route. A cloud API success is not physical verification; keep accepted or uncertain outcomes honest when fresh evidence is unavailable.

### Implemented native LAN building blocks

The following functions are implemented and tested with fictional data. None is invoked by
ordinary Core discovery, native JSON, CLI or MCP, and none publishes a LAN route.
The sequence below describes integration dependencies, not an enabled App flow.

| Step | Callable implementation | Evidence and boundary |
|---|---|---|
| Collect hints | `lan::discover(network, operation)` and `decode_discovery` | [ADR-0045](../adr/0045-bounded-lan-discovery-decoding.md): explicit private/link-local subnet, five-second total window, 64 candidates/256 datagrams, cancellation and socket closure. V2/V3 hints are unauthenticated; V1 XML is unsupported |
| Confirm a selected-device scan | `Session::prepare_meiju_lan_scan` / `scan_meiju_lan_candidate` | [ADR-0054](../adr/0054-trusted-meiju-lan-candidate-scan.md): protected local preflight, immutable 60-second device/network preview, consuming trusted consent and one collector invocation under the account lease. Rechecks metadata/membership and returns only the selected candidate or a non-unique outcome; no cloud, credential lookup, TCP or linking |
| Match the saved device | `MeijuAccount::reconcile_lan_candidate(selected, network, report, operation)` | [ADR-0050](../adr/0050-protected-lan-candidate-reconciliation.md): exact protected binding and listed membership; `NotObserved`, `Incomplete`, `Ambiguous` or a borrowed `UniqueCandidate`. No keys, networking, identity merge or route publication |
| Resolve V3 credentials | `MeijuAccount::lan_v3_handshake(transport, selected, method, operation)` | [ADR-0047](../adr/0047-account-bound-lan-credentials.md): fresh complete cloud home listing, one consistent target and one v2 token lookup. Explicit big/little-endian UDP-ID method; no default key, v1 fallback, alternate method, persistence or peer connection |
| Process V3 frames | `V3Handshake`, `V3Session`, `v3_frame_len` | [ADR-0046](../adr/0046-bounded-v3-lan-codec.md): protected buffers, bounded frames, direction/digest checks and nonwrapping request counters. No identity, freshness or acknowledgement inference |
| Process ordinary packets | `encode_lan_packet`, `decode_lan_packet`, `lan_packet_len` | [ADR-0048](../adr/0048-bounded-lan-packet-envelopes.md): bounded envelopes and expected six-byte target checks. Public AES/checksum material does not authenticate a peer |
| Perform one admitted exchange | `lan::exchange_v3` | [ADR-0046](../adr/0046-bounded-v3-lan-codec.md): one operation-owned TCP connection; command-send progress survives uncertainty. No retry, acceptance inference or persistent session |
| Query one status candidate | `lan::query_ac_v3`, `query_dishwasher_v3`, `query_refrigerator_v3` | [ADR-0051](../adr/0051-bounded-ac-lan-read-sequence.md) and [ADR-0053](../adr/0053-dishwasher-refrigerator-lan-reads.md): one handshake, appliance-message version query, then one family-specific query on the same connection. Both replies validate expected target and inner context; one inherited deadline and per-packet clock reads |

Credential lookup requires cloud connectivity. Protected inner session version 2
retains the original login client identifier needed by this request. Legacy inner
session version 1 still supports existing cloud reads/controls but requires
explicit same-account reauthorization before LAN credential lookup. It is not
silently rewritten. Outer protected payload 3 remains unchanged; current SQLite schema 5 stores
independent local account metadata.
Older binaries cannot read inner session version 2.

The composed query takes an already-admitted endpoint, protected handshake,
expected private target, injected `Clock`, explicit query sequence and existing
`Operation`. It does not select an endpoint or obtain credentials. Appliance
message version is negotiated before the status query; it is distinct from outer
V3 transport and is not a model/subtype identifier. Failure at either query,
cancellation, deadline or drop closes the socket without retry or partial state.

The pure `encode_appliance_query`/`decode_appliance_protocol` helpers admit AC,
E1 and CA message-version frames. `encode_ac_status_query` and
`decode_ac_c0_status` implement the standard AC/C0 path under
[ADR-0049](../adr/0049-ac-lan-query-and-c0-decoding.md). Its raw mode/fan codes and
optional ambient values have no proven observation time.

The E1/CA codecs in [ADR-0053](../adr/0053-dishwasher-refrigerator-lan-reads.md)
encode standard one-byte-body AA queries and decode selected general prefixes.
`DishwasherStatus` preserves raw status/mode/option/temperature codes, shortage
and door bits, and length-dependent remaining minutes. `RefrigeratorStatus`
contains raw mode flags and the two main compartments' power, target and actual
Celsius values. CA Fahrenheit, Toshiba, notifications and exception layouts are
refused; optional extension fields are not interpreted. All three query helpers
return native candidates, not Core Snapshots. Exact-model capability/freshness
mapping, LAN controls and physical support are not established by these codecs.

### Remaining route-admission work

Do not call the sequence above automatically after a unique discovery result.
Public IDs/checksums and saved membership do not authorize credential transmission.
Before enabling a product route, complete these separate gates:

1. Integrate trusted host selection of an assigned network and foreground network
   consent, with mobile permission/lifecycle acceptance. The typed Rust preview
   and consuming scan are implemented under ADR-0054; API 1.18 adds the separate
   [trusted C scan bridge](../adr/0058-native-lan-scan-bridge.md). Platform interface
   selection has an Android assigned-interface helper under
   [ADR-0059](../adr/0059-android-lan-network-selection.md); Flutter controller,
   runtime-permission and consent integration remain pending. Private address
   syntax is not proof of interface ownership. Do not ask ordinary JSON callers to
   supply private addresses, keys or a confirmation boolean.
2. Establish endpoint/account identity evidence and exact model/profile selection.
   The [six cloud model mappings](../compatibility.md#observed-cloud-read-models)
   are not evidence of LAN compatibility. Do not infer a protocol from a brand,
   marketing name, an A0 message-version reply or a successful public checksum.
3. Integrate the typed Core/Session connection-linking foundation in
   [ADR-0052](../adr/0052-trusted-connection-linking.md). Meiju still refuses its
   adapter hook: implement protected model/identity evidence and discovery that
   retains the full linked set before opting in. Its current builder returns one
   cloud connection. The foundation preserves local organization but does not
   provide Flutter consent or enable LAN routes. API 1.20 exposes the separate
   [trusted C linking bridge](../adr/0061-native-connection-link-bridge.md), but
   it cannot substitute for Meiju's adapter evidence. Ordinary discovery still rejects
   connection changes; bypassing that guard or duplicating cards is not integration.
4. Map only model-supported fields into declared component capabilities, with
   honest stale/freshness semantics. Register the route only after identity and
   contract validation; do not weaken cloud routing or uncertain-write rules.
5. Validate exact-model behavior on authorized hardware, then perform separately
   authorized controls and off-LAN cloud acceptance. Fictional vectors and
   loopback peers do not satisfy this gate.

The pinned AC source illustrates why model selection matters:

| Protected source profile | Source evidence | Consequence for HomeVerb |
|---|---|---|
| Product `22013279` | C0 temperatures can be stale; a separate 0x7e temperature layout is model-scoped | Do not publish its C0 temperatures as usable model observations; that alternative decoder is not implemented |
| Product `23096633`, subtype `1` | The source selects BB queries and model-specific offsets | Do not select the standard composed C0 path for this profile; BB is not implemented |
| Product `22251759`, subtype `32773` | The source notes useful C0 outdoor temperature and warns that another model's 0x7e mapping would suppress it | This is a field-specific source observation, not certification of all fields or the owner's appliances |
| Other or missing profile evidence | The upstream implementation has defaults and runtime detection | Defaults are not exact-model evidence; HomeVerb has no admitted LAN model table yet |

See the pinned [AC device source][ac-device-source]. No correspondence between
these source profiles and the owner's six marketing models has been established
by this repository's LAN work. Do not read private account data or contact an
appliance merely to fill this documentation gap.

## Fit the embedded Core

Reuse or port reviewed cloud requests, capability mappings, and LAN codecs into in-process Rust adapters. Keep the existing Core, capability contracts, and host architecture. There is no requirement to install HA, run a Python companion service, or call HA's control API.

The library's `MideaDevice` inherits from a Python thread and contains reconnect and refresh loops. Its CLI also documents plaintext credential and token/key caches. Those runtime and storage choices are unsuitable for direct reuse here. Replace them with the existing bounded Operation, cancellation, system secret store, and opaque local identity references. Do not copy raw packet or device-identifier logging.

The cloud integration also downloads protocol files and can run Lua locally. Do not transplant downloaded executable protocols or automatic polling into HomeVerb. Version one uses reviewed compile-time mappings. The inspected cloud control helper treats any non-`None` response as success; HomeVerb must separately establish provider acceptance and completion evidence. Do not copy optimistic attributes, default state values, or implicit command retries as verified behavior.

Every HTTP request and socket belongs to the current operation. A foreground read may authenticate, query, and close. A write uses Core's transmission phases and must never be replayed after an uncertain send. Do not declare independent setters without protocol evidence.

## Development sequence and acceptance

1. **Secure account and cloud enumeration:** review native login feasibility and implement bounded authentication/session handling, secure persistence, and automatic home/device retrieval. Test synthetic multi-home, empty, unsupported, partial/error, account/region isolation, repeated retrieval, expiry, and cancellation cases. This foundation does not require exact owner models.
2. **Cloud reads through Core:** map supported appliance data into capability descriptors and timestamped state. Keep refrigerator compartments on one Device and unavailable readings unknown. Test stale responses, offline devices, missing fields, identity preservation, and cleanup. Add compile-time registration and CLI/native entry points when usable.
3. **Cloud writes and physical acceptance:** record exact model/firmware/app/region, verify account retrieval and reads, then test explicitly authorized supported writes with independent read-back. Test provider rejection, expired sessions, lost acknowledgements, and no uncertain replay. A read-only prototype is an intermediate milestone, not the completed first integration.
4. **Additional LAN route:** port required framing/checksums/version handling and bounded sessions, including V3 where required. Use synthetic malformed/fragmented response tests before physical access. Add the route through reviewed identity confirmation without duplicating cards or weakening binding guards.
5. **Mobile acceptance:** implement the phone's secure store and native integration, then repeat the account-to-control flow with Wi-Fi disabled and no home computer/gateway. Test foreground cancellation and recovery. Desktop tests and protocol fixtures do not replace this acceptance.

The complete flow must demonstrate an existing Meiju account's devices appearing without re-pairing or manual device credentials, preserved organization after reauthorization, honest unsupported/offline/partial states, and permitted cloud reads/writes away from home. Cloud failure must remain visible; cached state or a working LAN path alone does not pass the remote-control gate.

Default priority is air conditioner, dishwasher, then refrigerator; this is an implementation order, not a model-support claim. Exact model information may change the order or reveal an unsupported protocol. Do not block source research, offline protocol tests, or adapter foundations solely because model details are pending. Preserve specific blockers for actual credentials, network access, and physical verification.

## Develop the native inventory stage

Run `cargo test -p homeverb-midea --offline --locked`. `ReadTransport` admits only the reviewed home-list, home-appliance and appliance-state read endpoints, with the exact account credential reference and caller's Operation. A future signed HTTPS transport must validate its fixed vendor destination, cap received bytes before allocating an unbounded body, and return response bytes through `SecretBytes`. It must not retry or reauthenticate implicitly. The protocol layer additionally rejects bodies larger than 1 MiB and applies the caller's shared deadline.

Inventory and `CloudId` are private native data: no Serialize implementation, no raw identifiers or appliance metadata in Debug/errors, and no direct SQLite/native JSON projection. Add encrypted identity mapping before converting them into stable local Device/Connection references. The returned family is only a protocol candidate. Preserve unknown families, and never translate `online_hint` into a verified state snapshot. Errors on individual homes remain explicit; session expiry stops subsequent requests; cancellation discards the return value without applying a partial replacement.

## Develop cloud state reads

`read_cloud_state` performs one explicit state query. `StateQuery::Default` sends an empty query object; `IndoorTemperature` sends the inspected AC query type and is rejected for other families. A future signed transport wraps that object as `command.query` beside the exact `applianceCode`, following `MeijuCloud.get_device_status` at the pinned revision. It must handle the new `ReadEndpoint::ApplianceState` variant. No automatic follow-up query, local Lua fallback or write is performed.

The native [state decoder](../../crates/midea/src/state.rs) uses these limited source mappings:

| Family / decoder component | Fields and projection | Boundary |
|---|---|---|
| [AC][ac-cloud-source] / `main` | `power` -> `power.state`; `indoor_temperature` -> current temperature; `temperature` plus `small_temperature` -> target temperature | Both target parts are required unless the protected selector chooses the reviewed single-field product mapping (23096245 with a known non-overriding subtype); that mapping reads only `temperature`. Writable limits never filter historical observations. Mode and wind-speed codes remain `vendor.midea.ac.*`; no universal fan enums or setter ranges |
| [CA][ca-cloud-source] / `fridge`, `freezer` | `storage_*` / `freezing_*` power and target fields; `refrigeration_real_temperature` / `freezing_real_temperature` -> current values | Two decoder slots for one local device, not proof of physical compartment support. Other zones remain unmapped |
| [E1][e1-cloud-source] / `main` | Program `mode`, `work_status`, `doorswitch`, lack flags, temperature and remaining minutes under `vendor.midea.dishwasher.*` | Preserve model-specific codes. In the inspected `7600016L` mapping, door code 1 means closed; do not manufacture a universal door-open or cycle-running boolean |

Finite numeric strings are normalized inside the adapter. Missing/null values remain absent; malformed recognized fields reject the whole response. Unknown fields, including undocumented timestamps, are not exported. Explicit non-Celsius temperature units are unsupported until their wire semantics are established. Defaults and mappings alone do not authorize capabilities or controls.

CloudState retains account/appliance identity privately and has redacted Debug with no Serialize implementation. `snapshot(local_device_id, component)` is a low-level projection and does not validate a local binding. The account's `read_bound_state` performs that identity check before requesting and projecting state; Core must still admit component/property descriptors. The projection emits allowlisted readings with cloud provenance, a fixed local receipt time, null observation time, and `stale: true`. The inspected response does not establish freshness, so this evidence cannot verify a write. A valid empty response stays empty; it is not an online indicator. See [ADR-0023](../adr/0023-meiju-cloud-state-evidence.md). Authentication approval, actual transport, model capability admission, physical testing and native UI account methods remain separate unfinished work.

[cloud-integration]: https://github.com/sususweet/midea_auto_cloud/tree/ce0c4b88224def0f6b53714312c19f71aa9c2a50
[meiju-cloud-source]: https://github.com/sususweet/midea_auto_cloud/blob/ce0c4b88224def0f6b53714312c19f71aa9c2a50/custom_components/midea_auto_cloud/core/cloud.py
[cloud-device-source]: https://github.com/sususweet/midea_auto_cloud/blob/ce0c4b88224def0f6b53714312c19f71aa9c2a50/custom_components/midea_auto_cloud/core/device.py
[ca-cloud-source]: https://github.com/sususweet/midea_auto_cloud/blob/ce0c4b88224def0f6b53714312c19f71aa9c2a50/custom_components/midea_auto_cloud/device_mapping/T0xCA.py
[ac-cloud-source]: https://github.com/sususweet/midea_auto_cloud/blob/ce0c4b88224def0f6b53714312c19f71aa9c2a50/custom_components/midea_auto_cloud/device_mapping/T0xAC.py
[e1-cloud-source]: https://github.com/sususweet/midea_auto_cloud/blob/ce0c4b88224def0f6b53714312c19f71aa9c2a50/custom_components/midea_auto_cloud/device_mapping/T0xE1.py
[ha]: https://github.com/georgezhao2010/midea_ac_lan/blob/7c5231ca0588d364aa30e3bb2b887b37d4359719/README.md
[library]: https://github.com/midea-lan/midea-local/tree/ef28169926914d15f40fe521b9cc3d3c2f553c59
[ac-guide]: https://github.com/georgezhao2010/midea_ac_lan/blob/7c5231ca0588d364aa30e3bb2b887b37d4359719/doc/AC.md
[e1-guide]: https://github.com/georgezhao2010/midea_ac_lan/blob/7c5231ca0588d364aa30e3bb2b887b37d4359719/doc/E1.md
[ca-guide]: https://github.com/georgezhao2010/midea_ac_lan/blob/7c5231ca0588d364aa30e3bb2b887b37d4359719/doc/CA.md
[ac-source]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/midealocal/devices/ac/message.py
[ac-device-source]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/midealocal/devices/ac/__init__.py
[e1-source]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/midealocal/devices/e1/__init__.py
[ca-source]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/midealocal/devices/ca/__init__.py
[ca-lua-1792]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/lua/ca/T_0000_CA_310A1792_2026050801.lua
[ca-lua-1586]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/lua/ca/T_0000_CA_310A1586_2025030701.lua
[device-source]: https://github.com/midea-lan/midea-local/blob/ef28169926914d15f40fe521b9cc3d3c2f553c59/midealocal/device.py

## Native account handoff

API 1.2 uses the same adapter for Core reads and native account operations. After
`connect_devices`, its already-retrieved inventory is checked against all protected
historical account bindings and published through `Core::publish_discovery`.
`refresh_devices` retrieves only the selected account, without login, and reports
the credential state after any binding-store mutation. An uncertain mutation stays
pending and blocks reuse. Partial retrieval preserves cards; recognized expired
sessions retain `AUTH_REQUIRED` even when the failure occurred within a home list.

The host returns public summaries and separate authentication/retrieval results.
It does not expose private `AccountRecord.credential_ref`, provider subjects or
appliance IDs. Native secret input, buffer ownership and frontend handling are
specified in [ADR-0026](../adr/0026-native-account-connection.md) and the
[account contract](../native-ui-contract.md#account-connection-and-refresh).

## Inspect saved membership for the UI

`MeijuAdapter::inspect_inventory(account_id, operation)` reads only the selected
account's protected map under its lease. The native `inspect_account_inventory`
query projects sorted local IDs and membership without provider identifiers.
Use it for explicit inspection of saved evidence; it performs no retrieval,
reauthorization, publication or write. See the [native handoff](../native-ui-contract.md#inspect-saved-account-inventory).
Existing local account details remain available without protected-store access.
Inspection failures must not start a network fallback or clear historical cards.

## Profile-scoped dishwasher pause, resume and cancellation

[ADR-0055](../adr/0055-profile-scoped-dishwasher-cycle-controls.md) admits separate
cycle actions for protected products 7600020L, 76006481, 7600649Q and 7600V1E7,
alongside the existing exact experimental model check. Pinned E1 mappings encode
pause as `operator: pause`, resume as `operator: start`, and cancellation as
`work_status: cancel`. All four have empty centralized-field lists.
[ADR-0063](../adr/0063-explicit-dishwasher-cycle-options.md) additionally admits
760Y0026, requiring an explicit `additional` value (0, 9, 10, 13 or 14) in the
command, exact startup grant and confirmation. This sets the chosen option; it
does not copy cached state or prove preservation. Product 7600016L remains
excluded pending wash-region and automatic-door domains. Never infer authority
or product identity from a successful earlier start.

Each action has independent startup permission and separate trusted approval,
with elevated non-idempotent execution, conservative cloud outcomes and no retry,
pre/post read, cache mutation or copied state. The [native handoff](../native-ui-contract.md#profile-scoped-dishwasher-cycle-operations-api-115)
defines the versioned startup contract and localized confirmation behavior.
Revision 5 also reads the optional `additional` code for protected product
760Y0026. This works in read-only sessions and uses retained protected profile
evidence across inventories omitting product fields. Explicitly refresh inventory
after upgrading, then request state on demand. Show known codes with existing
localized labels; keep unknown codes numeric and missing values unknown. Preserve
stale cloud evidence and never auto-fill a write from it. Tests cover default
read-only admission, retained profiles, legacy-descriptor refusal/recovery,
malformed-value cache preservation and absence of write authority.

Raw optional operator observations remain stale; physical cycle behavior and
off-LAN acceptance are unverified. This stage uses fictional accounts only.

## Profile-scoped dishwasher cycle starts

[ADR-0044](../adr/0044-profile-scoped-dishwasher-start.md) specifies reviewed E1
product selectors, program encoding and explicit additional-setting requirements.
Enable the adapter only through trusted host configuration; the matching exact
startup grant alone is insufficient without the separate trusted approval path.
Product 7600016L and unknown/default mappings remain unadmitted rather than losing
centralized settings. No assumption is made about the owner's protected product
code. Tests use fictional accounts and do not access the saved pilot profile.
See the [Flutter contract](../native-ui-contract.md#profile-scoped-dishwasher-starts-api-114)
for dynamic fields, confirmation and accepted/unknown receipts. Physical/off-LAN
behavior and preservation of other settings remain acceptance work.

## Dishwasher integration checkpoint

The API 1.21 phase extends product 760Y0026 cycle controls with explicit additional
options, exact startup grants and both supported confirmation locales. The
read-only extension adds revision-5 fixtures and protected additional-option
observations. The original four cycle profiles retain their contracts. No account
or appliance was accessed during these phases.

Local verification on October 16, 2026 passed `cargo test --workspace --offline
--locked` (480 passed; two environment-dependent tests ignored), workspace build,
Clippy and formatting; `scripts/verify_mvp.py` (35 tests),
`scripts/verify_native_contract.py` (33 methods, 54 examples and trusted C suites),
presentation tests (7). The preceding control phase also passed 62 Python tooling
tests and all Linux/Android/iOS jobs in remote run `38882708424` on commit
`406b212`; those remote results do not verify this subsequent observation change. Documentation, contract and
repository validation passed. An independent AST inspection of the pinned E1
source matched all 27 product/action/option combinations. These results establish
synthetic implementation behavior, not the owner's product identity, Flutter
integration, mobile builds or physical/off-LAN acceptance.
## Diagnose duplicate account bindings before reconciliation

After `DEVICE_IDENTITY_CONFLICT`, inspect the selected account's saved inventory
and pass its local account/device IDs to API 1.22 `inspect_device_conflicts`.
The query holds the registration lock and all relevant account leases and reads
saved protected maps without networking. It reports local counterpart references
and historical membership even when a candidate never became a card. Do not
turn those references into new cards or interpret equal IDs as physical proof.
An unavailable relevant account fails the complete query rather than hiding a
possible duplicate. See the [native contract](../native-ui-contract.md#inspect-saved-device-conflicts-api-122).

This supplies the missing diagnostic input for a later trusted account-choice
preview. That future operation still needs fresh protected identity/model
comparison, an explicit choice, stable-ID preservation, authority review and
recoverable atomic changes; this read-only query performs none of those writes.

Local verification for this phase: `cargo test --workspace --offline --locked`
passed 485 tests with two environment-dependent tests ignored; workspace build,
Clippy and formatting passed. The native contract runner passed all 34 methods
and generated 55 fictional examples; the CLI/MCP runtime runner passed 35 tests,
Python tooling passed 62 tests and presentation passed seven tests. Documentation,
contract and repository validators passed. The generated example ordering follows
the current runner; the only additional method is conflict inspection. No live
account, physical device, Flutter or mobile build was exercised in this phase.
