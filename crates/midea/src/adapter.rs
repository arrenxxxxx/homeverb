//! Compile-time, model-scoped cloud mappings. Controls require explicit host admission.

use crate::{
    Appliance, ApplianceFamily, BoundInventory, CloudTransport, DeviceBinding, LoginCredentials,
    MeijuAccount,
};
use async_trait::async_trait;
use homeverb_core::{
    AccountRecord, AccountVault, Adapter, AdapterOutcome, Clock, Operation, ValidatedCommand,
    WriteProgress,
};
use homeverb_domain::{
    Action, Capability, Component, Connection, Descriptor, Device, Error, Idempotency, Result,
    Risk, Snapshot, Transport, VerificationMethod,
};
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, LazyLock, Mutex, Weak},
};
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};
use uuid::Uuid;

const PROVIDER: &str = "midea.meiju";

mod conflicts;
pub use conflicts::{AccountDeviceReference, DeviceConflictInspection};
mod lan;
pub use lan::LanScanOutcome;
mod control_options;
pub use control_options::ControlOption;

// Exact model strings from the read-only cloud probe; not physical support certification.
const REVIEWED_WALL_AC_MODELS: &[&str] = &[
    "KFR-35G/N8HE1\u{2161}Pro",
    "KFR-35G/WF2",
    "KFR-72G/N8HA1Pro",
    "KFR-26G/N8VJC3",
];
const OTHER_READ_MODELS: &[(&str, ApplianceFamily)] = &[
    ("BCD-600WUFIPZM(E)", ApplianceFamily::Refrigerator),
    (
        "GX1200Max \u{5c0a}\u{4eab}\u{7248}",
        ApplianceFamily::Dishwasher,
    ),
];

fn model_family(model: &str) -> Option<ApplianceFamily> {
    if reviewed_wall_ac(model) {
        return Some(ApplianceFamily::AirConditioner);
    }
    OTHER_READ_MODELS
        .iter()
        .find(|(name, _)| *name == model)
        .map(|(_, family)| *family)
}

pub(crate) fn reviewed_wall_ac(model: &str) -> bool {
    REVIEWED_WALL_AC_MODELS.contains(&model)
}

fn capability(component: &str, id: &str, fields: &[(&str, &str, Option<&str>)]) -> Capability {
    Capability {
        schema_version: "1.0".into(),
        id: id.into(),
        component_id: Some(component.into()),
        revision: 1,
        properties: fields
            .iter()
            .map(|(name, kind, unit)| {
                let mut value = json!({"type":kind,"readable":true,"writable":false});
                if let Some(unit) = unit {
                    value["unit"] = json!(unit);
                }
                (name.to_string(), value)
            })
            .collect(),
        actions: BTreeMap::new(),
        events: BTreeMap::new(),
    }
}

fn descriptors(
    adapter: &MeijuAdapter,
    appliance: &Appliance,
    binding: DeviceBinding,
    account: Uuid,
    profile: Option<&crate::ProductProfile>,
) -> Descriptor {
    let temperature = profile
        .filter(|_| adapter.ac_temperature)
        .and_then(|profile| profile.temperature(appliance.model.as_deref()));
    let dishwasher = profile.and_then(crate::ProductProfile::dishwasher);
    let family = appliance
        .model
        .as_deref()
        .and_then(model_family)
        .filter(|family| *family == appliance.family);
    let mut capabilities = Vec::new();
    let temperatures = [
        ("current_temperature", "number", Some("celsius")),
        ("target_temperature", "number", Some("celsius")),
    ];
    match family {
        Some(ApplianceFamily::AirConditioner) => {
            let mut power = capability("main", "power", &[("state", "boolean", None)]);
            if adapter.ac_power {
                power.revision = 2;
                power.properties.get_mut("state").unwrap()["writable"] = json!(true);
                power.actions.insert("set".into(), power_action());
            }
            capabilities.push(power);
            let mut climate = capability("main", "climate", &temperatures);
            if let Some(profile) = temperature {
                climate.revision = 2;
                climate.properties.get_mut("target_temperature").unwrap()["writable"] = json!(true);
                climate
                    .actions
                    .insert("set".into(), temperature_action(profile));
            }
            capabilities.push(climate);
            let mut fan = capability(
                "main",
                "vendor.midea.ac",
                &[("mode", "string", None), ("wind_speed", "integer", None)],
            );
            if adapter.ac_fan {
                fan.revision = 2;
                fan.properties.get_mut("wind_speed").unwrap()["writable"] = json!(true);
                fan.actions.insert("set_fan_speed".into(), fan_action());
            }
            if adapter.ac_mode {
                fan.revision = 3;
                fan.properties.get_mut("mode").unwrap()["writable"] = json!(true);
                fan.actions.insert("activate_mode".into(), mode_action());
            }
            if let Some(profile) = profile.and_then(|p| p.ac_features(appliance.model.as_deref())) {
                fan.revision = 4;
                for feature in &profile.features {
                    fan.properties
                        .insert(feature.name.clone(), feature.property(adapter.ac_features));
                    if adapter.ac_features {
                        fan.actions.insert(feature.action_name(), feature.action());
                    }
                }
            }
            capabilities.push(fan);
        }
        Some(ApplianceFamily::Refrigerator) => {
            for component in ["fridge", "freezer"] {
                capabilities.push(capability(
                    component,
                    "power",
                    &[("state", "boolean", None)],
                ));
                capabilities.push(capability(component, "climate", &temperatures));
            }
            let fields: Vec<_> = crate::refrigerator::FLAGS
                .iter()
                .map(|name| (*name, "boolean", None))
                .chain(
                    crate::refrigerator::TEMPERATURES
                        .iter()
                        .map(|name| (*name, "number", Some("celsius"))),
                )
                .chain([("variable_mode", "string", None)])
                .collect();
            capabilities.push(capability("fridge", "vendor.midea.refrigerator", &fields));
            if profile.is_some_and(|p| p.three_zone_refrigerator(appliance.model.as_deref())) {
                capabilities.push(capability(
                    "variable",
                    "power",
                    &[("state", "boolean", None)],
                ));
                capabilities.push(capability("variable", "climate", &temperatures));
                let fields: Vec<_> = crate::refrigerator::DETAIL_FLAGS
                    .iter()
                    .map(|name| (*name, "boolean", None))
                    .chain(
                        crate::refrigerator::DOORS
                            .iter()
                            .map(|name| (*name, "string", None)),
                    )
                    .chain([("e_cleaning_percentage", "number", Some("percent"))])
                    .collect();
                capabilities.push(capability("fridge", crate::refrigerator::DETAILS, &fields));
            }
        }
        Some(ApplianceFamily::Dishwasher) => {
            let mut cycle = capability(
                "main",
                "vendor.midea.dishwasher",
                &[
                    ("mode", "string", None),
                    ("work_status", "string", None),
                    ("operator", "string", None),
                    ("doorswitch", "integer", None),
                    ("water_lack", "integer", None),
                    ("softwater_lack", "integer", None),
                    ("bright_lack", "integer", None),
                    ("temperature", "number", Some("celsius")),
                    ("remaining_minutes", "integer", Some("minutes")),
                ],
            );
            cycle.revision = 3;
            if dishwasher == Some(crate::dishwasher::DishwasherProfile::Additional) {
                cycle.revision = 5;
                cycle.properties.insert(
                    "additional".into(),
                    json!({"type":"integer","readable":true,"writable":false}),
                );
            }
            if let Some(profile) = dishwasher.filter(|_| adapter.dishwasher) {
                cycle.actions.insert("start_cycle".into(), profile.action());
            }
            if let Some(profile) = dishwasher.filter(|_| adapter.dishwasher_cycle) {
                cycle.revision = 6;
                for action in crate::DISHWASHER_CYCLE_ACTIONS {
                    cycle
                        .actions
                        .insert(action.action_name().into(), profile.cycle_action(action));
                }
            }
            capabilities.push(cycle);
            if profile.is_some_and(|p| p.gx_dishwasher(appliance.model.as_deref())) {
                capabilities.push(crate::dishwasher_readings::capability());
            }
        }
        _ => capabilities.push(capability("main", "vendor.midea.inventory", &[])),
    }
    let mut components = BTreeMap::<String, Vec<String>>::new();
    for cap in &capabilities {
        components
            .entry(cap.component_id.clone().unwrap())
            .or_default()
            .push(cap.id.clone());
    }
    let fallback = match appliance.family {
        ApplianceFamily::AirConditioner => "Air conditioner",
        ApplianceFamily::Dishwasher => "Dishwasher",
        ApplianceFamily::Refrigerator => "Refrigerator",
        _ => "Unsupported appliance",
    };
    Descriptor {
        device: Device {
            schema_version: "1.0".into(),
            id: binding.device_id.to_string(),
            alias: appliance
                .name
                .as_deref()
                .and_then(|name| homeverb_domain::local_name(name).ok())
                .unwrap_or_else(|| fallback.into()),
            brand: "Unknown".into(),
            model: appliance
                .model
                .clone()
                .unwrap_or_else(|| "Unknown model".into()),
            support_status: if family.is_some() {
                "experimental"
            } else {
                "unsupported"
            }
            .into(),
            components: components
                .into_iter()
                .map(|(id, capabilities)| Component { id, capabilities })
                .collect(),
            connections: vec![Connection {
                id: binding.connection_id.to_string(),
                adapter: PROVIDER.into(),
                transport: Transport::Cloud,
                account_id: Some(account.to_string()),
                identity_ref: binding.identity_ref.to_string(),
            }],
        },
        capabilities,
    }
}

/// Native account result before Core publication; never serialize the private account record.
pub struct AccountDiscovery {
    pub account: AccountRecord,
    pub descriptors: Result<Vec<Descriptor>>,
}

/// Protected local evidence for one account, not live discovery or permission.
pub struct AccountInventory {
    pub account: AccountRecord,
    pub devices: Vec<crate::DeviceInventoryMembership>,
}

/// Foreground on-demand adapter. Construction and local Core queries perform no account work.
pub struct MeijuAdapter {
    discovery_gate: AsyncMutex<()>,
    vault: Arc<AccountVault>,
    transport: Arc<dyn CloudTransport>,
    clock: Arc<dyn Clock>,
    lan_discovery: Arc<dyn crate::lan::LanDiscovery>,
    ac_power: bool,
    ac_fan: bool,
    ac_mode: bool,
    ac_temperature: bool,
    ac_features: bool,
    ac_feature_devices: Option<HashSet<String>>,
    dishwasher: bool,
    dishwasher_cycle: bool,
}

impl MeijuAdapter {
    pub fn new(
        vault: Arc<AccountVault>,
        transport: Arc<dyn CloudTransport>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            discovery_gate: AsyncMutex::default(),
            vault,
            transport,
            clock,
            lan_discovery: Arc::new(crate::lan::UdpLanDiscovery),
            ac_power: false,
            ac_fan: false,
            ac_mode: false,
            ac_temperature: false,
            ac_features: false,
            ac_feature_devices: None,
            dishwasher: false,
            dishwasher_cycle: false,
        }
    }

    async fn account_gate(id: Uuid, operation: &Operation) -> Result<OwnedMutexGuard<()>> {
        // Independent host handles in this process can open the same saved account.
        static GATES: LazyLock<Mutex<HashMap<Uuid, Weak<AsyncMutex<()>>>>> =
            LazyLock::new(Mutex::default);
        operation
            .run(async {
                let gate = {
                    let mut gates = GATES.lock().expect("Account gate registry poisoned");
                    gates.retain(|_, gate| gate.strong_count() > 0);
                    if let Some(gate) = gates.get(&id).and_then(Weak::upgrade) {
                        gate
                    } else {
                        let gate = Arc::new(AsyncMutex::new(()));
                        gates.insert(id, Arc::downgrade(&gate));
                        gate
                    }
                };
                Ok(gate.lock_owned().await)
            })
            .await
    }

    /// Trusted host opt-in to experimental descriptors; this grants no write authority.
    /// Core still requires an exact device/component/argument/cloud grant.
    pub fn with_ac_power_control(mut self) -> Self {
        self.ac_power = true;
        self
    }

    /// Admit the reviewed vendor fan presets only; Core grants remain independently required.
    pub fn with_ac_fan_control(mut self) -> Self {
        self.ac_fan = true;
        self
    }

    /// Admit combined power-on and mode selection; this grants no independent power authority.
    pub fn with_ac_mode_control(mut self) -> Self {
        self.ac_mode = true;
        self
    }
    /// Admit only temperature mappings selected from retained protected product evidence.
    pub fn with_ac_temperature_control(mut self) -> Self {
        self.ac_temperature = true;
        self
    }

    /// Admit reported optional settings from protected profiles; grants remain exact.
    pub fn with_ac_feature_control(mut self) -> Self {
        self.ac_features = true;
        self
    }

    /// Limit supplemental foreground reads to exact devices admitted by the host.
    pub fn with_ac_feature_devices(mut self, devices: impl IntoIterator<Item = String>) -> Self {
        self.ac_feature_devices = Some(devices.into_iter().collect());
        self
    }

    /// Admit reviewed elevated dishwasher starts; exact grants and trusted approval remain required.
    pub fn with_dishwasher_control(mut self) -> Self {
        self.dishwasher = true;
        self
    }

    /// Admit reviewed cycle and power requests independently of program-start authority.
    pub fn with_dishwasher_cycle_control(mut self) -> Self {
        self.dishwasher_cycle = true;
        self
    }

    /// Local metadata only; a stored credential is not proof of current authorization.
    pub async fn accounts(&self, operation: &Operation) -> Result<Vec<AccountRecord>> {
        Ok(self
            .vault
            .list(operation)
            .await?
            .into_iter()
            .filter(|record| record.provider == PROVIDER && record.region == "CN")
            .collect())
    }

    pub async fn account(&self, id: Uuid, operation: &Operation) -> Result<AccountRecord> {
        homeverb_core::valid_account_id(id)?;
        self.accounts(operation)
            .await?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or_else(|| {
                Error::new(
                    "ACCOUNT_NOT_FOUND",
                    "The selected Meiju account does not exist.",
                )
            })
    }

    /// Read only the selected account under its lease; never refresh or publish descriptors.
    pub async fn inspect_inventory(
        &self,
        id: Uuid,
        operation: &Operation,
    ) -> Result<AccountInventory> {
        self.account(id, operation).await?;
        let _gate = Self::account_gate(id, operation).await?;
        let account = MeijuAccount::open(self.vault.lease(id, operation).await?, operation).await?;
        let devices = account.inspect_inventory(operation).await?;
        Ok(AccountInventory {
            account: account.record().clone(),
            devices,
        })
    }

    /// Change only local presentation metadata, even when secure storage is unavailable.
    pub async fn rename_account(
        &self,
        id: Uuid,
        label: &str,
        operation: &Operation,
    ) -> Result<AccountRecord> {
        let mut lease = self.vault.lease(id, operation).await?;
        if lease.record().provider != PROVIDER || lease.record().region != "CN" {
            return Err(Error::new(
                "ACCOUNT_NOT_FOUND",
                "The selected Meiju account does not exist.",
            ));
        }
        lease.rename(label, operation).await?;
        Ok(lease.record().clone())
    }

    pub async fn remove_account(
        &self,
        id: Uuid,
        expected_device_ids: &[String],
        operation: &Operation,
    ) -> Result<homeverb_core::AccountRemovalResult> {
        self.vault
            .remove_account(id, PROVIDER, "CN", expected_device_ids, operation)
            .await
    }

    pub async fn connect_devices(
        &self,
        credentials: LoginCredentials,
        existing: Option<Uuid>,
        label: &str,
        operation: &Operation,
    ) -> Result<AccountDiscovery> {
        let report = crate::connect(
            &self.vault,
            self.transport.as_ref(),
            credentials,
            existing,
            label,
            operation,
        )
        .await?;
        let descriptors = match report.retrieval {
            Ok(bound) => {
                self.discover_inner(Some(report.account.id), Some(bound), operation)
                    .await
            }
            Err(error) => Err(error),
        };
        Ok(AccountDiscovery {
            account: report.account,
            descriptors,
        })
    }

    pub async fn prepare_identity_recovery(
        &self,
        credentials: LoginCredentials,
        account_id: Uuid,
        operation: &Operation,
    ) -> Result<crate::PendingIdentityRecovery> {
        crate::account::identity_recovery::prepare(
            &self.vault,
            self.transport.as_ref(),
            credentials,
            account_id,
            operation,
        )
        .await
    }

    /// Trusted user confirmation only; ordinary login cannot reconcile changed identities.
    pub async fn confirm_identity_recovery(
        &self,
        preview: crate::PendingIdentityRecovery,
        operation: &Operation,
    ) -> Result<AccountDiscovery> {
        let report =
            crate::account::identity_recovery::confirm(&self.vault, preview, operation).await?;
        let descriptors = match report.retrieval {
            Ok(bound) => {
                self.discover_inner(Some(report.account.id), Some(bound), operation)
                    .await
            }
            Err(error) => Err(error),
        };
        Ok(AccountDiscovery {
            account: report.account,
            descriptors,
        })
    }

    pub async fn refresh_devices(
        &self,
        id: Uuid,
        operation: &Operation,
    ) -> Result<AccountDiscovery> {
        self.reload_devices(id, false, operation).await
    }

    pub async fn recover_devices(
        &self,
        id: Uuid,
        operation: &Operation,
    ) -> Result<AccountDiscovery> {
        self.reload_devices(id, true, operation).await
    }

    async fn reload_devices(
        &self,
        id: Uuid,
        recover: bool,
        operation: &Operation,
    ) -> Result<AccountDiscovery> {
        self.accounts(operation)
            .await?
            .into_iter()
            .find(|record| record.id == id)
            .ok_or_else(|| {
                Error::new(
                    "ACCOUNT_NOT_FOUND",
                    "The selected Meiju account does not exist.",
                )
            })?;
        let (account, retrieval) = {
            let _discovery = operation
                .run(async { Ok(self.discovery_gate.lock().await) })
                .await?;
            let _registration = self.vault.lock_registration(operation).await?;
            let _gate = Self::account_gate(id, operation).await?;
            let lease = self.vault.lease(id, operation).await?;
            let record = lease.record().clone();
            if recover {
                let report = MeijuAccount::recover(lease, self.transport.as_ref(), operation).await;
                (report.account, report.retrieval)
            } else {
                match MeijuAccount::open(lease, operation).await {
                    Ok(mut account) => {
                        let retrieval = account.retrieve(self.transport.as_ref(), operation).await;
                        (account.record().clone(), retrieval)
                    }
                    Err(error) => (record, Err(error)),
                }
            }
        };
        let descriptors = match retrieval {
            Ok(bound) => self.discover_inner(Some(id), Some(bound), operation).await,
            Err(error) => Err(error),
        };
        Ok(AccountDiscovery {
            account,
            descriptors,
        })
    }

    async fn discover_inner(
        &self,
        target: Option<Uuid>,
        mut prefetched: Option<BoundInventory>,
        operation: &Operation,
    ) -> Result<Vec<Descriptor>> {
        let _discovery = operation
            .run(async { Ok(self.discovery_gate.lock().await) })
            .await?;
        let _registration = self.vault.lock_registration(operation).await?;
        let mut output = Vec::new();
        let mut physical_ids = HashSet::new();
        let mut accounts = Vec::new();
        for record in self.vault.list(operation).await? {
            if record.provider != PROVIDER || record.region != "CN" {
                continue;
            }
            let gate = Self::account_gate(record.id, operation).await?;
            let account =
                MeijuAccount::open(self.vault.lease(record.id, operation).await?, operation)
                    .await?;
            accounts.push((account, gate));
        }
        // Hold every account lease through the identity check so concurrent retrieval cannot
        // change the protected map between accounts. No descriptors escape on any failure.
        if let Some(id) = target
            && !accounts
                .iter()
                .any(|(account, _)| account.record().id == id)
        {
            return Err(Error::new(
                "ACCOUNT_NOT_FOUND",
                "The selected Meiju account does not exist.",
            ));
        }
        for (account, _) in &mut accounts {
            let selected = target.is_none_or(|id| account.record().id == id);
            let bound = if selected {
                Some(match prefetched.take() {
                    Some(bound) => bound,
                    None => account.retrieve(self.transport.as_ref(), operation).await?,
                })
            } else {
                None
            };
            if bound
                .as_ref()
                .is_some_and(|bound| !bound.inventory.is_complete())
            {
                if bound.as_ref().is_some_and(|bound| {
                    bound
                        .inventory
                        .failures
                        .iter()
                        .any(|failure| failure.error.code == "AUTH_REQUIRED")
                }) {
                    return Err(Error::new(
                        "AUTH_REQUIRED",
                        "The platform account requires user-side authorization.",
                    ));
                }
                return Err(Error::new(
                    "MIDEA_INVENTORY_PARTIAL",
                    "Cloud retrieval was incomplete; existing device cards were preserved.",
                ));
            }
            for id in account.bound_appliances(operation).await? {
                if !physical_ids.insert(id) {
                    return Err(Error::new(
                        "DEVICE_IDENTITY_CONFLICT",
                        "An appliance is visible through multiple accounts and requires explicit reconciliation.",
                    ));
                }
            }
            if let Some(bound) = bound {
                let profiles = if self.ac_temperature
                    || self.dishwasher
                    || self.dishwasher_cycle
                    || bound.inventory.appliances.iter().any(|appliance| {
                        matches!(
                            appliance.family,
                            ApplianceFamily::AirConditioner
                                | ApplianceFamily::Dishwasher
                                | ApplianceFamily::Refrigerator
                        )
                    }) {
                    account.product_profiles(operation).await?
                } else {
                    Default::default()
                };
                for (appliance, binding) in bound.inventory.appliances.iter().zip(bound.bindings) {
                    output.push(descriptors(
                        self,
                        appliance,
                        binding,
                        account.record().id,
                        profiles.get(&binding.device_id),
                    ));
                }
            }
        }
        operation.run(async { Ok(output) }).await
    }
}

#[async_trait]
impl Adapter for MeijuAdapter {
    fn id(&self) -> &str {
        PROVIDER
    }

    async fn discover(&self, operation: &Operation) -> Result<Vec<Descriptor>> {
        self.discover_inner(None, None, operation).await
    }

    async fn read(
        &self,
        device: &Device,
        component: &str,
        connection: &Connection,
        operation: &Operation,
    ) -> Result<Snapshot> {
        let family = model_family(&device.model)
            .filter(|_| device.support_status == "experimental")
            .ok_or_else(|| {
                Error::new(
                    "CAPABILITY_UNSUPPORTED",
                    "This exact model has no admitted cloud read mapping.",
                )
            })?;
        let id = connection
            .account_id
            .as_deref()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| {
                Error::new(
                    "DEVICE_IDENTITY_CONFLICT",
                    "The cloud connection has no valid local account binding.",
                )
            })?;
        let _gate = Self::account_gate(id, operation).await?;
        let (mut account, payload) =
            MeijuAccount::open_loaded(self.vault.lease(id, operation).await?, operation).await?;
        let reference = account.record().credential_ref;
        let include_features = self.ac_features
            && self
                .ac_feature_devices
                .as_ref()
                .is_none_or(|ids| ids.contains(&device.id));
        let read = async |payload: &crate::account::Payload| {
            payload.validate_read_model(device, family)?;
            let session = payload.cloud_session()?;
            let reads = session.reads(self.transport.as_ref(), reference);
            payload
                .read_bound_state_with_features(
                    &reads,
                    device,
                    component,
                    connection,
                    self.clock.as_ref(),
                    operation,
                    include_features,
                )
                .await
        };
        let result = read(&payload).await;
        if result
            .as_ref()
            .is_err_and(|error| error.code == "AUTH_REQUIRED")
            && payload.can_renew_login()
        {
            drop(payload);
            account
                .renew_login(self.transport.as_ref(), operation)
                .await?;
            return read(&account.load(operation).await?).await;
        }
        result
    }

    async fn execute(
        &self,
        validated: &ValidatedCommand,
        connection: &Connection,
        progress: WriteProgress,
        operation: &Operation,
    ) -> Result<AdapterOutcome> {
        let command = validated.command();
        if command.component_id != "main" {
            return Err(crate::control::unsupported());
        }
        let cycle_action = crate::DishwasherCycleAction::parse(&command.action);
        let dishwasher = command.capability == "vendor.midea.dishwasher"
            && (command.action == "start_cycle" || cycle_action.is_some());
        let ac_feature = self.ac_features
            && command.capability == "vendor.midea.ac"
            && command.action.starts_with("set_")
            && command.action != "set_fan_speed";
        if dishwasher && !validated.has_user_approval() {
            return Err(Error::new(
                "POLICY_DENIED",
                "Controlling a dishwasher requires trusted user approval.",
            ));
        }
        // Repeat the fixed adapter contract even if public stored metadata was modified.
        let control = match (command.capability.as_str(), command.action.as_str()) {
            ("power", "set") if self.ac_power => {
                power_action().validate_arguments(&command.arguments)?;
                Some(crate::control::CloudControl::Power {
                    power: if command.arguments["state"].as_bool().unwrap() {
                        "on"
                    } else {
                        "off"
                    },
                })
            }
            ("vendor.midea.ac", "set_fan_speed") if self.ac_fan => {
                fan_action().validate_arguments(&command.arguments)?;
                Some(crate::control::CloudControl::FanSpeed {
                    wind_speed: command.arguments["wind_speed"].as_f64().unwrap() as u8,
                })
            }
            ("vendor.midea.ac", "activate_mode") if self.ac_mode => {
                mode_action().validate_arguments(&command.arguments)?;
                Some(crate::control::CloudControl::ActivateMode {
                    power: "on",
                    mode: serde_json::from_value(command.arguments["mode"].clone())
                        .map_err(|_| Error::invalid())?,
                })
            }
            ("climate", "set") if self.ac_temperature => None,
            ("vendor.midea.ac", _) if ac_feature => None,
            ("vendor.midea.dishwasher", "start_cycle") if self.dishwasher => None,
            ("vendor.midea.dishwasher", _) if self.dishwasher_cycle && cycle_action.is_some() => {
                None
            }
            _ => return Err(crate::control::unsupported()),
        };
        let id = connection
            .account_id
            .as_deref()
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| {
                Error::new(
                    "DEVICE_IDENTITY_CONFLICT",
                    "The cloud connection has no valid local account binding.",
                )
            })?;
        let _gate = Self::account_gate(id, operation).await?;
        let (account, payload) =
            MeijuAccount::open_loaded(self.vault.lease(id, operation).await?, operation).await?;
        let appliance = payload.bound_appliance(&command.device_id, connection)?;
        let family = if dishwasher {
            ApplianceFamily::Dishwasher
        } else {
            ApplianceFamily::AirConditioner
        };
        if appliance.family != family
            || appliance.model.as_deref().and_then(model_family) != Some(family)
        {
            return Err(crate::control::unsupported());
        }
        let session = payload.cloud_session()?;
        let control = match control {
            Some(control) => control,
            None if ac_feature => {
                let profile = appliance
                    .product_profile
                    .ac_features(appliance.model.as_deref())
                    .ok_or_else(crate::control::unsupported)?;
                let name = command
                    .action
                    .strip_prefix("set_")
                    .ok_or_else(crate::control::unsupported)?;
                let feature = profile
                    .feature(name)
                    .ok_or_else(crate::control::unsupported)?;
                feature.action().validate_arguments(&command.arguments)?;
                let reads = session.reads(self.transport.as_ref(), account.record().credential_ref);
                let mut state = crate::read_cloud_state(
                    &reads,
                    account.record().credential_ref,
                    &appliance,
                    crate::StateQuery::Default,
                    self.clock.as_ref(),
                    operation,
                )
                .await?;
                for query in profile.queries_for(feature) {
                    if feature.observed(&state.ac_fields)?.is_some() {
                        break;
                    }
                    let supplemental = crate::read_cloud_state(
                        &reads,
                        account.record().credential_ref,
                        &appliance,
                        query,
                        self.clock.as_ref(),
                        operation,
                    )
                    .await?;
                    state.ac_fields.extend(supplemental.ac_fields);
                }
                profile.control(feature, &command.arguments, &state.ac_fields)?
            }
            None if dishwasher => {
                let profile = appliance
                    .product_profile
                    .dishwasher()
                    .ok_or_else(crate::control::unsupported)?;
                match cycle_action {
                    Some(action) => profile.cycle_control(action, &command.arguments)?,
                    None => profile.control(&command.arguments)?,
                }
            }
            None => {
                let profile = appliance
                    .product_profile
                    .temperature(appliance.model.as_deref())
                    .ok_or_else(crate::control::unsupported)?;
                temperature_action(profile).validate_arguments(&command.arguments)?;
                profile.control(&command.arguments["target_temperature"])?
            }
        };
        crate::control::execute(
            &session,
            self.transport.as_ref(),
            &appliance.id,
            control,
            &progress,
            operation,
        )
        .await
    }
}

fn temperature_action(profile: crate::temperature::TemperatureProfile) -> Action {
    Action {
        parameters: json!({"type":"object","properties":{"target_temperature":profile.parameter()},"required":["target_temperature"],"additionalProperties":false}),
        ..power_action()
    }
}

fn fan_action() -> Action {
    Action {
        parameters: json!({"type":"object","properties":{"wind_speed":{"type":"integer","enum":crate::AC_FAN_SPEEDS}},"required":["wind_speed"],"additionalProperties":false}),
        ..power_action()
    }
}

fn mode_action() -> Action {
    Action {
        parameters: json!({"type":"object","description":"Turn on the AC and activate the selected vendor mode in one cloud request.",
            "properties":{"mode":{"type":"string","enum":crate::AC_MODES}},"required":["mode"],"additionalProperties":false}),
        ..power_action()
    }
}

fn power_action() -> Action {
    Action {
        parameters: json!({"type":"object","properties":{"state":{"type":"boolean"}},"required":["state"],"additionalProperties":false}),
        transports: vec![Transport::Cloud],
        idempotency: Idempotency::SetValue,
        risk: Risk::Low,
        atomic: false,
        independent_fields: false,
        // Cloud state has no trustworthy observation time or completion correlation.
        verification: VerificationMethod::Unavailable,
    }
}
