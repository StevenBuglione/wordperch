import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import 'common.dart';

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

String troubleTitle(ReaderStrings w, ServerChange change) =>
    switch ((change.goingBack, change.state)) {
      (false, ChangeState.wentBack) => w.updatesFailed(change.version),
      (false, _) => w.updatesNotStarted(change.version),
      (true, _) => w.updatesBackFailed(change.version),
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
  'disk_full' => w.updatesFaultDisk,
  'server_not_ready' => w.updatesFaultNotReady,
  'version_changed' => w.updatesFaultChanged,
  'updates_elsewhere' => w.updatesFaultElsewhere,
  'manager_unavailable' => w.updatesFaultManager,
  'busy' || 'change_running' => w.updatesFaultBusy,
  _ => null,
};

String updateRefusal(ReaderStrings w, Object failure) =>
    (failure is ApiFailure ? updateFault(w, failure.code) : null) ??
    humanError(failure);
