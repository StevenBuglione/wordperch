import 'package:material_ui/material_ui.dart';

import '../../data/server_updates.dart';
import '../../domain/server_updates.dart';
import '../i18n/language.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/settings_list.dart';
import '../settings/pane.dart';
import 'agent_downloads.dart' show openTerms;
import 'common.dart';
import 'server_card.dart';
import 'server_words.dart';
import 'update_words.dart';

typedef UpdateChoices = ({
  ValueChanged<String> start,
  ValueChanged<EarlierVersion> goBack,
  ValueChanged<bool> automatic,
  VoidCallback steps,
});

class UpdatePage extends StatelessWidget {
  const UpdatePage(this.watch, this.choose, {super.key});
  final ServerUpdateWatch watch;
  final UpdateChoices choose;

  VoidCallback? _free(VoidCallback run) => watch.busy ? null : run;

  @override
  Widget build(BuildContext context) {
    if (watch.failure case final failure?) {
      return ServerAway(failure, watch.look);
    }
    final update = watch.update;
    final card = UpdateCard(watch, choose);
    final still = update != null && !update.changing;
    final news = still ? _new(context, update) : const <Widget>[];
    final ways = still ? _ways(context, update) : const <Widget>[];
    return PaneFlow(
      [card, ...news, ...ways],
      head: [card],
      first: news.isEmpty ? ways : news,
      second: news.isEmpty ? const [] : ways,
      untitled: (false, news.isNotEmpty),
    );
  }

  List<Widget> _new(BuildContext context, ServerUpdate update) {
    final w = context.words;
    final trouble = update.managed ? update.trouble : null;
    return [
      if (trouble == null) ...[
        if (update.returned > 0)
          SettingsGroup([
            SettingsLine(
              w.updatesBroughtBack(update.returned, update.returned),
            ),
          ]),
        if (update.whatsNew.isNotEmpty) _news(context, update),
        if (update.latest != null && !update.managed)
          SettingsGroup([
            SettingsLine(
              w.updateHow,
              leading: const LiveTile(ServerPlace.advanced),
              open: choose.steps,
            ),
          ], footer: '${w.updateWho} ${w.updateBackupFirst}'),
      ],
    ];
  }

  List<Widget> _ways(BuildContext context, ServerUpdate update) {
    final w = context.words;
    final trouble = update.managed ? update.trouble : null;
    return [
      if (update.automatic case final on? when update.managed)
        SettingsGroup([
          SettingsSwitch(
            w.updatesAutomatic,
            watch.busy ? null : choose.automatic,
            on: on,
            leading: const LiveTile(ServerPlace.automatic),
          ),
        ], footer: w.updatesAutomaticNote),
      if (update.back case final back? when trouble == null)
        _earlier(context, back),
    ];
  }

  Widget _news(BuildContext context, ServerUpdate update) {
    final w = context.words;
    return SettingsGroup(
      title: update.latest == null ? w.updatesNewsHere : w.updatesNews,
      indent: 20,
      [
        for (final line in update.whatsNew) SettingsLine(line),
        if (update.notes case final notes?)
          SettingsLine(
            w.updatesMore,
            action: true,
            open: _free(() => openTerms(context, notes)),
          ),
      ],
    );
  }

  Widget _earlier(BuildContext context, EarlierVersion back) {
    final w = context.words;
    final since = dateAt(context, back.since);
    return SettingsGroup([
      SettingsLine(
        w.updatesBack(back.version),
        leading: const LiveTile(ServerPlace.restore),
        open: _free(() => choose.goBack(back)),
      ),
    ], footer: since == null ? null : w.updatesBackSince(since));
  }
}

class UpdateCard extends StatefulWidget {
  const UpdateCard(this.watch, this.choose, {super.key});
  final ServerUpdateWatch watch;
  final UpdateChoices choose;

  @override
  State<UpdateCard> createState() => _UpdateCardState();
}

class _UpdateCardState extends State<UpdateCard>
    with SingleTickerProviderStateMixin, KeepsBird<UpdateCard> {
  ServerUpdateWatch get _watch => widget.watch;

  @override
  HomeState get firstState => _state;

  @override
  Api? get greets => null;

  @override
  void didUpdateWidget(UpdateCard old) {
    super.didUpdateWidget(old);
    bird.become(_state);
  }

  HomeState get _state => switch (_watch.update) {
    null => HomeState.checking,
    ServerUpdate(changing: true) => updatingState(_watch),
    ServerUpdate(managed: true, trouble: _?) => HomeState.trouble,
    ServerUpdate(latest: _?) => HomeState.update,
    _ => HomeState.fine,
  };

  ({ServerSaid said, String? since, VoidCallback? act}) _news() {
    final w = context.words;
    final update = _watch.update;
    ServerSaid said(String title, [String? note, String? action]) =>
        (title: title, note: note, action: action, later: null);
    if (update == null) {
      return (said: said(w.adminChecking), since: null, act: null);
    }
    if (update.change case final change? when update.changing) {
      return (
        said: updatingSaid(w, change, _watch),
        since: w.updatesLeave,
        act: null,
      );
    }
    if (update.trouble case final change? when update.managed) {
      final again = _again(update, change);
      return (
        said: said(
          troubleTitle(w, change),
          troubleNote(w, change, update.current),
          again == null ? null : w.updatesAgain,
        ),
        since: change.goingBack || change.state != ChangeState.wentBack
            ? null
            : w.updatesFailedNote,
        act: again,
      );
    }
    if (update.latest case final latest?) {
      final tonight = update.managed && update.automatic == true;
      return (
        said: said(
          w.updatesVersion(latest),
          tonight ? w.updatesTonight : w.updatesHave(update.current),
          update.managed ? w.updatesNow : null,
        ),
        since: null,
        act: () => widget.choose.start(latest),
      );
    }
    final version = w.updatesVersion(update.current);
    if (!update.checks) {
      return (said: said(version, w.updateOffNote), since: null, act: null);
    }
    return switch (dateAt(context, update.checkedAt)) {
      null => (said: said(version, w.updatesUnchecked), since: null, act: null),
      final checked => (
        said: said(w.updatesFine, version),
        since: w.updatesCheckedAt(checked),
        act: null,
      ),
    };
  }

  VoidCallback? _again(ServerUpdate update, ServerChange change) =>
      switch (update.back) {
        _ when !change.goingBack => () => widget.choose.start(change.version),
        final back? => () => widget.choose.goBack(back),
        null => null,
      };

  @override
  Widget build(BuildContext context) {
    final news = _news();
    final change = _watch.update?.change;
    return ServerCard(
      bird,
      news.said,
      state: _state,
      since: news.since,
      share: _watch.update?.changing ?? false ? change?.share : null,
      act: _watch.busy || news.said.action == null ? null : news.act,
    );
  }
}
