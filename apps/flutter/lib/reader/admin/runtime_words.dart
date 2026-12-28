import '../i18n/language.dart';

String runKind(ReaderStrings w, Object? kind) => switch (kind) {
  'status' => w.adminRunStatus,
  'sign_in' => w.adminRunSignIn,
  'sign_out' => w.adminRunSignOut,
  'explain' => w.adminRunAnswer,
  'settings' => w.adminRunSettings,
  'credentials' => w.adminRunCredentials,
  _ => w.adminRunOther,
};

String? runOutcome(ReaderStrings w, Object? outcome) => switch (outcome) {
  'running' => w.adminRunRunning,
  'completed' => w.adminRunCompleted,
  'failed' => w.adminRunFailed,
  'stopped' => w.adminRunStopped,
  'refused' => w.adminRunRefused,
  'discarded' => w.adminRunDiscarded,
  _ => outcome as String?,
};

String filterState(ReaderStrings w, Object? state) => switch (state) {
  'stopped' => w.adminProxyStopped,
  'running' => w.adminProxyRunning,
  'restarting' => w.adminProxyRestarting,
  'failed' => w.adminProxyFailed,
  _ => '$state',
};

String? filterReason(ReaderStrings w, Object? reason) => switch (reason) {
  'not-allowed' => w.adminFilterNotListed,
  'private-address' => w.adminFilterHome,
  'dns' || 'dial' => w.adminFilterUnreached,
  'not-connect' ||
  'bad-target' ||
  'port' ||
  'not-a-name' ||
  'unreadable' => w.adminFilterNotWeb,
  _ => reason as String?,
};
