import '../../data/api.dart' show ApiFailure;
import '../../domain/server_care.dart';
import '../../domain/server_matter.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import 'address_words.dart';
import 'place.dart';

typedef ServerSaid = ({
  String title,
  String? note,
  String? action,
  String? later,
});

ServerSaid matterSaid(
  ReaderStrings w,
  ServerMatter matter,
  List<SetupPart> partsLeft,
) => switch (matter) {
  AlertMatter(:final alert) => (
    title: _alert(w, alert).title,
    note: _alert(w, alert).note,
    action: switch (alert.fix) {
      null => null,
      ServerFix.backUp => w.backupsNow,
      ServerFix.backups => w.careOpenBackups,
      ServerFix.libraries => w.careOpenLibrary,
      ServerFix.plugins => w.careOpenPlugins,
      ServerFix.plugin => w.carePluginOpen,
      ServerFix.problems => w.careOpenProblems,
      ServerFix.update => w.careOpenUpdate,
      ServerFix.address => w.careOpenAddress,
    },
    later: w.careNotNow,
  ),
  NeedMatter(need: ServerNeed.setup) => (
    title: w.serverFinishSetup,
    note: [
      for (final (n, part) in partsLeft.indexed)
        n == 0 ? _part(w, part) : w.midway(_part(w, part)),
    ].join(', '),
    action: w.setupContinueSetup,
    later: w.clientIMDone,
  ),
  NeedMatter(need: ServerNeed.library) => (
    title: w.serverReady,
    note: w.serverReadyNote,
    action: w.serverAddBooks,
    later: null,
  ),
  NeedMatter(need: ServerNeed.people) => (
    title: w.serverInviteTitle,
    note: w.serverInviteNote,
    action: w.readerInviteTitle,
    later: null,
  ),
};

String _part(ReaderStrings w, SetupPart part) => switch (part) {
  SetupPart.owner => w.setupBecomeOwner,
  SetupPart.books => w.setupPhoneBooks,
  SetupPart.ai => w.setupPhoneAi,
  SetupPart.people => w.setupPhonePeople,
};

({String title, String note}) _alert(ReaderStrings w, ServerAlert alert) =>
    switch (alert.kind) {
      'backup_failed' => (
        title: w.careBackupFailed,
        note: w.careBackupFailedNote,
      ),
      'backup_missing' => (
        title: w.careBackupMissing,
        note: w.careBackupFailedNote,
      ),
      'copy_failed' => (title: w.careCopyFailed, note: w.careCopyFailedNote),
      'copy_gone' => (title: w.careCopyGone, note: w.careCopyGoneNote),
      'disk_full' => (
        title: w.careDiskFull(w.figures(alert.name)),
        note: w.careDiskFullNote,
      ),
      'library_silent' => (
        title: w.careLibrarySilent(alert.name),
        note: w.careLibrarySilentNote,
      ),
      'approval_waiting' => (
        title: w.careApproval(alert.name),
        note: w.careApprovalNote,
      ),
      'update_failed' => (
        title: w.careUpdateFailed(alert.name),
        note: w.careUpdateFailedNote,
      ),
      'address_trouble' => (
        title: w.careAddress,
        note: addressFault(w, alert.name) ?? w.addressFaultStopped,
      ),
      'sign_in_ends' => (
        title: switch (alert.name) {
          '0' => w.careSignInToday,
          '1' => w.careSignInTomorrow,
          final days => w.careSignInEnds(days),
        },
        note: w.addressAgainNote,
      ),
      'server_update' => (
        title: w.serverNewVersion,
        note: w.serverNewVersionNote(alert.name),
      ),
      ServerAlert.pluginFailed => (
        title: w.carePluginFailed(alert.name),
        note: w.carePluginFailedNote,
      ),
      _ => (title: w.careUnknown, note: w.careUnknownNote),
    };

ServerPlace matterPlace(ServerMatter matter) => switch (matter) {
  AlertMatter(:final alert) => switch (alert.kind) {
    _ when !alert.understood => ServerPlace.problems,
    'library_silent' => ServerPlace.libraries,
    'approval_waiting' || ServerAlert.pluginFailed => ServerPlace.plugins,
    'server_update' || 'update_failed' => ServerPlace.updates,
    'address_trouble' || 'sign_in_ends' => ServerPlace.address,
    'copy_failed' || 'copy_gone' => ServerPlace.storage,
    'disk_full' => ServerPlace.problems,
    _ => ServerPlace.backups,
  },
  NeedMatter(need: ServerNeed.setup) => ServerPlace.setup,
  NeedMatter(need: ServerNeed.library) => ServerPlace.libraries,
  NeedMatter(need: ServerNeed.people) => ServerPlace.people,
};

HomeState matterState(ServerMatter matter) => switch (matter) {
  AlertMatter(:final alert) =>
    alert.kind == 'server_update' ? HomeState.update : HomeState.trouble,
  NeedMatter() => HomeState.fresh,
};

ServerSaid unreachableSaid(ReaderStrings w, Object failure) {
  final away = failure is! ApiFailure || failure.unavailable;
  return (
    title: away ? w.serverUnreachable : w.serverCheckFailed,
    note: away ? w.serverUnreachableNote : null,
    action: w.commonTryAgain,
    later: null,
  );
}

String birdSaid(ReaderStrings w, HomeMoment moment) => switch (moment.state) {
  HomeState.update => w.serverBirdLetter,
  HomeState.trouble => w.serverBirdLooks,
  HomeState.unreachable => w.serverBirdDark,
  HomeState.busy => w.serverBirdWorks,
  _ when moment.asleep => w.serverBirdSleeps,
  _ => w.serverBirdSits,
};
