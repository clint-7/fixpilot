// Types that mirror the Rust model (src-tauri/src/model.rs). Rust serializes with camelCase.

export type Severity = "critical" | "warning" | "info";
export type Classification = "confirmed" | "warning" | "potential";
export type AiProvider = "openai" | "anthropic" | "gemini" | "openai_compatible" | "ollama";

export interface CpuInfo {
  manufacturer: string | null;
  model: string | null;
  architecture: string | null;
  physicalCores: number | null;
  logicalCores: number | null;
  baseFrequencyMhz: number | null;
  currentFrequencyMhz: number | null;
  maxFrequencyMhz: number | null;
  utilizationPercent: number | null;
  temperatureC: number | null;
  powerWatts: number | null;
  socket: string | null;
  cacheL2Kb: number | null;
  cacheL3Kb: number | null;
  processorId: string | null;
}

export interface GpuInfo {
  manufacturer: string | null;
  model: string | null;
  kind: string | null;
  dedicatedMemoryBytes: number | null;
  sharedMemoryBytes: number | null;
  utilizationPercent: number | null;
  temperatureC: number | null;
  coreClockMhz: number | null;
  memoryClockMhz: number | null;
  driverVersion: string | null;
  driverDate: string | null;
  powerWatts: number | null;
}

export interface MemoryModule {
  slot: string | null;
  manufacturer: string | null;
  partNumber: string | null;
  capacityBytes: number | null;
  speedMhz: number | null;
  configuredSpeedMhz: number | null;
  memoryType: string | null;
  formFactor: string | null;
}

export interface MemoryHardware {
  totalBytes: number;
  usedBytes: number;
  availableBytes: number;
  utilizationPercent: number;
  swapTotalBytes: number;
  swapUsedBytes: number;
  memoryType: string | null;
  speedMhz: number | null;
  channelConfiguration: string | null;
  modules: MemoryModule[];
}

export interface MotherboardInfo {
  manufacturer: string | null;
  model: string | null;
  version: string | null;
  biosVendor: string | null;
  biosVersion: string | null;
  biosDate: string | null;
  firmwareMode: string | null;
  systemManufacturer: string | null;
  systemModel: string | null;
  uuid: string | null;
}

export interface StorageDevice {
  name: string;
  manufacturer: string | null;
  model: string | null;
  kind: string | null;
  interface: string | null;
  capacityBytes: number | null;
  freeBytes: number | null;
  fileSystem: string | null;
  mountPoint: string | null;
  firmware: string | null;
  smartStatus: string | null;
  temperatureC: number | null;
  healthPercent: number | null;
  powerOnHours: number | null;
  readErrors: number | null;
  writeErrors: number | null;
  mediaErrors: number | null;
  percentageUsed: number | null;
  predictionFailure: boolean | null;
  isRemovable: boolean | null;
  details: string[];
  warnings: string[];
}

export interface DisplayInfo {
  name: string;
  manufacturer: string | null;
  year: number | null;
  width: number | null;
  height: number | null;
  refreshRateHz: number | null;
}

export interface SimpleDevice {
  name: string;
  manufacturer: string | null;
  status: string | null;
  detail: string | null;
}

export interface NetworkAdapter {
  name: string;
  manufacturer: string | null;
  macAddress: string | null;
  speedBps: number | null;
  adapterType: string | null;
  ipAddresses: string[];
  gateways: string[];
  dnsServers: string[];
  dhcpEnabled: boolean | null;
  connected: boolean | null;
}

export interface BatteryInfo {
  name: string;
  chargePercent: number | null;
  status: string | null;
  designCapacityMwh: number | null;
  fullCapacityMwh: number | null;
  currentCapacityMwh: number | null;
  healthPercent: number | null;
  cycleCount: number | null;
  voltageMv: number | null;
  estimatedTimeMin: number | null;
}

export interface FanInfo {
  name: string;
  speedRpm: number | null;
  percent: number | null;
  status: string | null;
}

export interface SensorInfo {
  name: string;
  kind: string;
  value: number;
  unit: string;
  source: string | null;
}

export interface HardwareInfo {
  cpu: CpuInfo;
  gpus: GpuInfo[];
  memory: MemoryHardware;
  motherboard: MotherboardInfo;
  storage: StorageDevice[];
  displays: DisplayInfo[];
  audioDevices: SimpleDevice[];
  networkAdapters: NetworkAdapter[];
  battery: BatteryInfo | null;
  fans: FanInfo[];
  sensors: SensorInfo[];
  connectedDevices: SimpleDevice[];
  platform: string;
  collectedAt: string;
  dataGaps: string[];
}

export interface OsInfo {
  name: string | null;
  version: string | null;
  kernelVersion: string | null;
  architecture: string | null;
  hostname: string | null;
  installDate: string | null;
  uptimeSeconds: number;
  bootTime: string | null;
}

export interface DriverInfo {
  name: string;
  version: string | null;
  provider: string | null;
  date: string | null;
}

export interface DriverIssue {
  device: string;
  errorCode: string;
  description: string | null;
}

export interface ProcessInfo {
  pid: number;
  name: string;
  cpuPercent: number;
  memoryBytes: number;
}

export interface StartupApp {
  name: string;
  command: string | null;
  location: string | null;
  enabled: boolean | null;
}

export interface ServiceInfo {
  name: string;
  displayName: string | null;
  status: string | null;
  startMode: string | null;
}

export interface SystemError {
  timestamp: string;
  source: string;
  severity: string;
  eventId: string | null;
  message: string;
}

export interface PowerConfig {
  activeScheme: string | null;
  batterySaver: boolean | null;
  notes: string[];
}

export interface NetworkInterfaceConfig {
  name: string;
  ipAddresses: string[];
  gateway: string | null;
  dnsServers: string[];
  dhcpEnabled: boolean | null;
  up: boolean | null;
}

export interface NetworkConfig {
  defaultGateway: string | null;
  dnsServers: string[];
  interfaces: NetworkInterfaceConfig[];
  gatewayReachable: boolean | null;
}

export interface SystemInfo {
  os: OsInfo;
  driversTotal: number;
  drivers: DriverInfo[];
  driverIssues: DriverIssue[];
  processes: ProcessInfo[];
  startupApps: StartupApp[];
  services: ServiceInfo[];
  systemErrors: SystemError[];
  power: PowerConfig;
  network: NetworkConfig;
  hardwareInterfaces: string[];
  collectedAt: string;
  dataGaps: string[];
}

export interface SensorReading {
  label: string;
  valueC: number;
}

export interface FanReading {
  label: string;
  rpm: number;
}

export interface GpuSample {
  name: string;
  utilizationPercent: number | null;
  temperatureC: number | null;
  memoryUsedBytes: number | null;
  memoryTotalBytes: number | null;
  coreClockMhz: number | null;
  memoryClockMhz: number | null;
  powerWatts: number | null;
}

export interface ClockReading {
  label: string;
  mhz: number;
}

export interface MonitoringSample {
  timestamp: string;
  uptimeSeconds: number;
  cpuUtilizationPercent: number;
  cpuPerCore: number[];
  cpuFrequencyMhz: number | null;
  cpuTemperatureC: number | null;
  cpuPowerWatts: number | null;
  memoryUsedBytes: number;
  memoryTotalBytes: number;
  memoryUtilizationPercent: number;
  swapUsedBytes: number;
  swapTotalBytes: number;
  gpu: GpuSample | null;
  diskReadBytesPerSec: number;
  diskWriteBytesPerSec: number;
  networkReceivedBytesPerSec: number;
  networkTransmittedBytesPerSec: number;
  temperatures: SensorReading[];
  fans: FanReading[];
  clocks: ClockReading[];
  batteryPercent: number | null;
  batteryStatus: string | null;
  batteryPowerWatts: number | null;
  batteryTimeRemainingMin: number | null;
}

export interface MonitoringSummary {
  sampleCount: number;
  windowSeconds: number;
  cpuAvgPercent: number;
  cpuMaxPercent: number;
  cpuSamplesAbove90: number;
  cpuTempMaxC: number | null;
  memAvgPercent: number;
  memMaxPercent: number;
  memMinAvailablePercent: number | null;
  swapUsedPercentMax: number | null;
  gpuTempMaxC: number | null;
  gpuUtilMaxPercent: number | null;
  diskReadMaxMbS: number | null;
  diskWriteMaxMbS: number | null;
  diskBusyPercentMax: number | null;
  batteryHealthPercent: number | null;
  batteryCycleCount: number | null;
  cpuThrottleSuspected: boolean;
}

export interface Finding {
  id: string;
  ruleId: string;
  title: string;
  description: string;
  severity: Severity;
  classification: Classification;
  component: string;
  evidence: string[];
  possibleCauses: string[];
  recommendedActions: string[];
  confidence: number;
  timestamp: string;
}

export interface DiagnosticSummary {
  critical: number;
  warning: number;
  info: number;
  confirmed: number;
  potential: number;
}

export interface DiagnosticReport {
  id: string;
  generatedAt: string;
  platform: string;
  findings: Finding[];
  summary: DiagnosticSummary;
  checksRun: number;
  dataGaps: string[];
  monitoring: MonitoringSummary;
}

export interface SavedReport {
  id: string;
  generatedAt: string;
  platform: string;
  report: DiagnosticReport;
  machine: string | null;
}

export interface AiSettings {
  provider: AiProvider | string;
  model: string;
  baseUrl: string;
  temperature: number;
  maxTokens: number;
  saveHistory: boolean;
}

export interface AppSettings {
  theme: "dark" | "light" | "system" | string;
  samplingIntervalMs: number;
  ai: AiSettings;
}

export interface AiShareOptions {
  includeHardware: boolean;
  includeMemoryModules: boolean;
  includeStorage: boolean;
  includeNetwork: boolean;
  includeProcesses: boolean;
  includeStartupApps: boolean;
  includeServices: boolean;
  includeSystemErrors: boolean;
  includeHostname: boolean;
  includeSerials: boolean;
}

export interface AiPayloadPreview {
  payloadJson: string;
  sizeBytes: number;
  summary: string[];
  excludedCategories: string[];
  local: boolean;
}

export interface AiAnalysis {
  id: string;
  createdAt: string;
  provider: string;
  model: string;
  local: boolean;
  parsed: boolean;
  problemIdentification: string;
  severity: string;
  facts: string[];
  hypotheses: string[];
  evidence: string[];
  possibleRootCauses: string[];
  confidence: number | null;
  additionalTests: string[];
  troubleshooting: string[];
  documentation: string[];
  limitations: string[];
  rawText: string;
}

export interface ConnectionStatus {
  ok: boolean;
  message: string;
  models: string[];
  latencyMs: number | null;
}

export interface BenchmarkMetric {
  label: string;
  value: string;
}

export interface BenchmarkResult {
  id: string;
  kind: string;
  label: string;
  score: number;
  scoreUnit: string;
  durationMs: number;
  stopped: boolean;
  metrics: BenchmarkMetric[];
  conditions: string[];
  createdAt: string;
}

export interface AppInfo {
  name: string;
  tagline: string;
  version: string;
  platform: string;
  dataDir: string;
  configDir: string;
  logDir: string;
}

export interface ResetOptions {
  reports: boolean;
  aiHistory: boolean;
  benchmarks: boolean;
  settings: boolean;
  credentials: boolean;
}

export interface ResetOutcome {
  removed: string[];
  deletedKeys: string[];
  messages: string[];
}

export type PageId = "overview" | "hardware" | "monitoring" | "diagnostics" | "performance" | "storage" | "os" | "ai" | "reports" | "settings";
