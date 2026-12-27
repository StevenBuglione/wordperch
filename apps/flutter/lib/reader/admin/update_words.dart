import '../../data/server_updates.dart';
import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import '../server/moment.dart';
import 'common.dart';
import 'server_words.dart';

String changeTitle(ReaderStrings w, ServerChange change) => change.goingBack
    ? w.updatesGoingBack(change.version)
    : w.updatesGoing(change.version);

String changeNote(ReaderStrings w, ChangeState state) => switch (state) {
  ChangeState.asked || ChangeState.preparing => w.updatesPreparing,
  ChangeState.trying => w.updatesTrying,
  ChangeState.backingUp => w.updatesBackingUp,
  ChangeState.restarting => w.updatesRestarting,
  _ => w.updatesChecking,
};

HomeState updatingState(ServerUpdateWatch watch) =>
    watch.late ? HomeState.unreachable : HomeState.busy;

ServerSaid updatingSaid(
  ReaderStrings w,
  ServerChange change,
  ServerUpdateWatch watch,
) => (
  title: watch.late ? w.updatesLate : changeTitle(w, change),
  note: watch.late
      ? w.updatesLateNote
      : changeNote(w, watch.away ? ChangeState.restarting : change.state),
  action: null,
  later: null,
);

String troubleTitle(ReaderStrings w, ServerChange change) =>
    switch ((change.goingBack, change.state)) {
      (false, ChangeState.wentBack) => w.updatesFailed(change.version),
      (false, _) => w.updatesNotStarted(change.version),
      (true, _) => w.updatesBackFailed(change.version),
    };

String newerNote(ReaderStrings w, ServerUpdate update) => switch (update) {
  ServerUpdate(setAside: true) => w.updatesFailedNote,
  ServerUpdate(managed: true, automatic: true) => w.updatesTonight,
  _ => w.updatesHave(update.current),
};

String troubleNote(ReaderStrings w, ServerChange change, String current) {
  final cause = updateFault(w, change.code) ?? change.cause;
  return [
    if (change.state == ChangeState.wentBack)
      w.updatesReturned(current)
    else
      w.updatesNothing(current),
    ?cause,
  ].join('\n\n');
}

String? updateFault(ReaderStrings w, String? code) => switch (code) {
  'disk_space' || 'disk_full' => w.updatesFaultDisk,
  'rehearsal_failed' => w.updatesFaultRehearsal,
  'update_backup_failed' => w.updatesFaultBackup,
  'interrupted' => w.updatesFaultInterrupted,
  'version_set_aside' => w.updatesFaultAside,
  'server_not_ready' ||
  'update_went_back' ||
  'rollback_undone' => w.updatesFaultNotReady,
  'version_changed' => w.updatesFaultChanged,
  'updates_elsewhere' => w.updatesFaultElsewhere,
  'manager_unavailable' => w.updatesFaultManager,
  'busy' => w.updatesFaultBusy,
  _ => null,
};

String updateRefusal(ReaderStrings w, Object failure) =>
    (failure is ApiFailure ? updateFault(w, failure.code) : null) ??
    humanError(failure);
