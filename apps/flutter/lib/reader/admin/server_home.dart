import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/marketplace.dart';
import '../../data/server_updates.dart';
import '../../domain/server_care.dart';
import '../../domain/server_matter.dart';
import '../i18n/language.dart';
import '../market/item_page.dart';
import '../server/list_action.dart';
import '../server/live_tile.dart';
import '../server/moment.dart';
import '../server/settings_list.dart';
import '../settings/fresh.dart';
import '../settings/heading.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import '../wide/settings_pill.dart';
import 'backups.dart';
import 'common.dart';
import 'music.dart';
import 'place.dart';
import 'server_address.dart';
import 'server_card.dart';
import 'server_name.dart';
import 'server_update.dart';
import 'server_watch.dart';
import 'server_words.dart';
import 'update_words.dart';
import 'video.dart';

class ServerHome extends StatefulWidget {
  const ServerHome(
    this.api,
    this.overview, {
    required this.open,
    required this.setUp,
    this.offer,
    super.key,
  });
  final Api api;
  final Json overview;
  final ValueChanged<OwnerPlace> open;
  final VoidCallback setUp;
  final Widget? offer;

  @override
  State<ServerHome> createState() => _ServerHomeState();
}

class _ServerHomeState extends State<ServerHome>
    with
        KeepsFresh<ServerHome>,
        SingleTickerProviderStateMixin,
        KeepsBird<ServerHome> {
  Api get api => widget.api;
  late final watch = ServerWatch(
    api,
    widget.overview,
    failed: (error) => toast(context, humanError(error)),
  );
  late final updates = ServerUpdateWatch(
    api,
    expired: () => const OwnerExpired().dispatch(context),
  );
  late bool _music = OwnerMusic.known(api) ?? false;
  late bool _video = OwnerVideo.known(api) ?? false;
  late bool _address = SecureAddress.known(api) ?? false;
  bool _reviewing = false, _wasUpdating = false, _all = false;

  static const _few = 2;

  @override
  HomeState get firstState => HomeState.checking;

  @override
  Api get greets => api;

  @override
  void initState() {
    super.initState();
    watch.addListener(_heard);
    updates.addListener(_heard);
    unawaited(look());
  }

  @override
  void didUpdateWidget(ServerHome old) {
    super.didUpdateWidget(old);
    watch.see(widget.overview);
  }

  @override
  void dispose() {
    watch.dispose();
    updates.dispose();
    super.dispose();
  }

  @override
  Future<void> look() =>
      Future.wait([watch.look(), updates.look(), _lookForPlaces()]);

  Future<void> _lookForPlaces() async {
    final (music, video, address) = await (
      OwnerMusic.offered(api),
      OwnerVideo.offered(api),
      SecureAddress.offered(api),
    ).wait;
    if (!mounted || (music, video, address) == (_music, _video, _address)) {
      return;
    }
    setState(() {
      _music = music;
      _video = video;
      _address = address;
    });
  }

  void _heard() {
    bird.become(_state);
    if (_wasUpdating && !_updating) unawaited(watch.look());
    _wasUpdating = _updating;
    setState(() {
      _reviewing = _reviewing && watch.setAside.isNotEmpty;
    });
  }

  bool get _updating => updates.update?.changing ?? false;

  bool get _unchecked => watch.check == AlertCheck.failed;

  bool get _backingUp =>
      watch.backingUp &&
      switch (watch.matters.firstOrNull) {
        AlertMatter(:final alert) => alert.aboutBackups || alert.calm,
        NeedMatter() => false,
        null => true,
      };

  bool get _headed => _onCard != null;

  ServerMatter? get _onCard => _updating || _backingUp || _failedAlone
      ? null
      : watch.matters.firstOrNull;

  bool get _failedAlone => _unchecked && !watch.matters.any(_isAlert);

  static bool _isAlert(ServerMatter matter) => matter is AlertMatter;

  HomeState get _state => _updating
      ? updatingState(updates)
      : _backingUp
      ? HomeState.busy
      : _failedAlone
      ? HomeState.unreachable
      : switch (_onCard) {
          final matter? => matterState(matter),
          null when watch.checking => HomeState.checking,
          null => HomeState.fine,
        };

  void _again() => unawaited(watch.look());

  void _act(ServerMatter matter) => switch (matter) {
    AlertMatter(:final alert) when alert.fix != null => unawaited(
      _fix(alert.fix!, alert),
    ),
    AlertMatter() => null,
    NeedMatter(need: ServerNeed.setup) => widget.setUp(),
    NeedMatter(need: ServerNeed.library) => widget.open(OwnerPlace.libraries),
    NeedMatter(need: ServerNeed.people) => widget.open(OwnerPlace.readers),
  };

  Future<void> _openPlugin(String id) async {
    final shop = PluginShop(api);
    final item = (await shop.browse()).items
        .where((one) => one.id == id)
        .firstOrNull;
    if (!mounted) return;
    if (item == null) return widget.open(OwnerPlace.plugins);
    await openPreference<void>(context, PluginItemPage(shop, item));
  }

  Future<void> _fix(ServerFix fix, ServerAlert alert) => watch.during(() async {
    switch (fix) {
      case ServerFix.backUp:
        await api.call(Operation.startBackupJob);
        if (mounted) await BackupsPage.open(context, api);
      case ServerFix.backups:
        await BackupsPage.open(context, api);
      case ServerFix.libraries:
        widget.open(OwnerPlace.libraries);
      case ServerFix.plugins:
        widget.open(OwnerPlace.plugins);
      case ServerFix.plugin:
        await _openPlugin(alert.subject);
      case ServerFix.problems:
        widget.open(OwnerPlace.problems);
      case ServerFix.update:
        widget.open(OwnerPlace.updates);
      case ServerFix.address:
        widget.open(OwnerPlace.address);
    }
  });

  void _putOff(ServerMatter matter) => switch (matter) {
    AlertMatter(:final alert) => unawaited(watch.snooze(alert)),
    NeedMatter() => unawaited(watch.finishSetup()),
  };

  String? _since(ServerMatter matter) {
    if (matter is! AlertMatter || matter.alert.calm) return null;
    final date = dateAt(context, matter.alert.since);
    final w = context.words;
    return date == null ? null : w.careSince(w.midway(date));
  }

  ServerSaid _said() {
    final w = context.words;
    ServerSaid plain(String title, [String? note]) =>
        (title: title, note: note, action: null, later: null);
    if (updates.update?.change case final change? when _updating) {
      return updatingSaid(w, change, updates);
    }
    if (_onCard case final matter?) {
      return matterSaid(w, matter, watch.partsLeft);
    }
    if (_backingUp) {
      final share = watch.backups?.share;
      return plain(
        w.backupsRunning,
        share == null
            ? null
            : w.serverBusyShare(w.readerPercent((share * 100).round())),
      );
    }
    if (_failedAlone) {
      return (
        title: w.serverCheckFailed,
        note: null,
        action: w.commonTryAgain,
        later: null,
      );
    }
    if (watch.checking) return plain(w.adminChecking);
    final last = dateAt(context, watch.lastBackup);
    return plain(
      watch.aside ? w.serverElseFine : w.serverFine,
      last == null
          ? watch.knowsBackups
                ? w.backupsNone
                : null
          : watch.nights?.lastNight ?? false
          ? w.serverBackedUpLastNight(timeAt(context, watch.lastBackup!))
          : w.serverLastBackup(last),
    );
  }

  Widget _card() {
    final matter = _onCard;
    return ServerCard(
      bird,
      _said(),
      state: _state,
      books: watch.books != 0,
      since: matter == null ? null : _since(matter),
      share: _updating ? updates.update?.change?.share : null,
      act: matter == null
          ? _again
          : watch.busy
          ? null
          : () => _act(matter),
      putOff: matter == null || watch.busy ? null : () => _putOff(matter),
    );
  }

  Widget _matters(List<ServerMatter> matters) => LayoutBuilder(
    builder: (context, box) {
      final abreast = PillsBeside.fit(context, box);
      final folded = !_all && matters.length > _few + 1;
      return SettingsGroup([
        for (final matter in folded ? matters.take(_few) : matters)
          _compact(matter, abreast: abreast, dated: !folded),
        if (folded)
          SettingsLine(
            context.words.wideServerMore('${matters.length - _few}'),
            leading: const LiveTile(ServerPlace.aside),
            trailing: const ListArrow(turns: 1),
            open: () => setState(() => _all = true),
          ),
      ]);
    },
  );

  Widget _compact(
    ServerMatter matter, {
    required bool abreast,
    required bool dated,
  }) {
    final free = !watch.busy && !_updating;
    final said = matterSaid(context.words, matter, watch.partsLeft);
    return Padding(
      key: ValueKey(matter.id),
      padding: EdgeInsets.fromLTRB(0, 4, 20, abreast ? 4 : 8),
      child: PillsBeside(
        abreast: abreast,
        pills: [
          if (said.later case final words?)
            PillButton(words, free ? () => _putOff(matter) : null),
          if (said.action case final words?)
            PillButton(words, free ? () => _act(matter) : null),
        ],
        child: SettingsLine(
          said.title,
          detail: [?said.note, if (dated) ?_since(matter)].join('\n'),
          leading: LiveTile(matterPlace(matter)),
        ),
      ),
    );
  }

  Widget _matter(ServerMatter matter, {bool aside = false}) {
    final said = matterSaid(context.words, matter, watch.partsLeft);
    final free = !watch.busy && !_updating;
    return SettingsGroup(key: ValueKey(matter.id), [
      SettingsLine(
        said.title,
        detail: [?said.note, ?_since(matter)].join('\n'),
        leading: LiveTile(matterPlace(matter)),
      ),
      ListSteps([
        if (said.action case final words?)
          (words: words, run: free ? () => _act(matter) : null),
        if (said.later case final words? when !aside)
          (words: words, run: free ? () => _putOff(matter) : null),
      ]),
    ]);
  }

  List<Widget> _setAside() {
    final w = context.words, aside = watch.setAside;
    if (aside.isEmpty) return const [];
    return [
      Semantics(
        expanded: _reviewing,
        child: SettingsGroup([
          SettingsLine(
            aside.length == 1
                ? w.careSetAsideOne
                : w.careSetAsideMany('${aside.length}'),
            leading: const LiveTile(ServerPlace.aside),
            trailing: ListArrow(turns: _reviewing ? 3 : 1),
            open: () => setState(() => _reviewing = !_reviewing),
          ),
        ]),
      ),
      if (_reviewing)
        for (final alert in aside) _matter(AlertMatter(alert), aside: true),
    ];
  }

  Widget _line(
    ServerPlace look,
    OwnerPlace place, {
    String? value,
    int badge = 0,
    TileMark mark = TileMark.none,
    VoidCallback? open,
  }) => SettingsLine(
    place.title(context.words),
    value: value,
    badge: badge,
    leading: LiveTile(look, clock: bird, mark: mark),
    open: open ?? () => widget.open(place),
  );

  String? _counted(
    int? count,
    String Function(int count, String shown) words,
  ) => count == null
      ? null
      : words(count, MaterialLocalizations.of(context).formatDecimal(count));

  String? _people() {
    final w = context.words;
    final people = _counted(watch.people, w.serverPeopleCount);
    if (people == null || watch.invited == 0) return people;
    return '$people, ${_counted(watch.invited, w.serverInvited)}';
  }

  String? _backups() {
    final w = context.words, nights = watch.nights;
    if (watch.backingUp) return w.backupsRunning;
    if (watch.backupFailed && nights != null) return w.serverBackupUnfinished;
    if (nights?.lastNight ?? false) return w.serverLastNight;
    if (dateAt(context, watch.lastBackup) case final last?) return last;
    if (nights?.nextTonight ?? false) return w.serverFirstTonight;
    return watch.knowsBackups ? w.serverNoneYet : null;
  }

  List<Widget> _places() {
    final w = context.words;
    final trouble = watch.backupTrouble;
    return [
      SettingsGroup([
        _line(
          ServerPlace.people,
          OwnerPlace.readers,
          value: _people(),
          badge: watch.messages ?? 0,
          mark: watch.invited > 0 ? TileMark.egg : TileMark.none,
        ),
        _line(
          ServerPlace.libraries,
          OwnerPlace.libraries,
          value: watch.books == 0
              ? w.serverNoBooks
              : _counted(watch.books, w.adminLibraryBooks),
        ),
        if (_music)
          _line(
            ServerPlace.music,
            OwnerPlace.music,
            value: watch.musicFolders == 0
                ? w.serverNoneYet
                : _counted(watch.musicFolders, w.serverMusicFolders),
          ),
        if (_video) _line(ServerPlace.video, OwnerPlace.video),
        _line(
          ServerPlace.plugins,
          OwnerPlace.plugins,
          value: watch.plugins == 0
              ? w.serverNoneYet
              : _counted(watch.plugins, (_, shown) => shown),
        ),
        _line(ServerPlace.days, OwnerPlace.specialDays),
      ]),
      SettingsGroup([
        _line(
          ServerPlace.backups,
          OwnerPlace.backups,
          value: _backups(),
          badge: trouble ? 1 : 0,
          mark: trouble
              ? TileMark.missed
              : watch.lastBackup == null
              ? TileMark.none
              : TileMark.kept,
          open: () => BackupsPage.open(context, api),
        ),
        ServerUpdateRow(
          updates.update,
          () => widget.open(OwnerPlace.updates),
          clock: bird,
        ),
        _line(
          ServerPlace.problems,
          OwnerPlace.problems,
          value: watch.openProblems == 0
              ? w.serverNoProblems
              : _counted(watch.openProblems, (_, shown) => shown),
        ),
      ]),
      SettingsGroup([
        ServerNameRow(api),
        if (_address) _line(ServerPlace.address, OwnerPlace.address),
        _line(ServerPlace.advanced, OwnerPlace.advanced),
      ]),
    ];
  }

  @override
  Widget build(BuildContext context) {
    final further = watch.matters.skip(_headed ? 1 : 0).toList();
    final [reading, keeping, naming] = _places();
    final wide = SettingsPane.holds(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _card(),
        if (!wide)
          for (final matter in further) _matter(matter)
        else if (further.isNotEmpty)
          _matters(further),
        ..._setAside(),
        if (wide)
          PaneColumns([reading, ?widget.offer], [keeping, naming])
        else ...[
          ?widget.offer,
          reading,
          keeping,
          naming,
        ],
      ],
    );
  }
}

class PlaceRow extends StatelessWidget {
  const PlaceRow(this.place, this.open, {super.key});
  final OwnerPlace place;
  final ValueChanged<OwnerPlace> open;
  @override
  Widget build(BuildContext context) => PhoneRow(
    place.title(context.words),
    leading: PreferenceIcon(place.name, place.icon),
    onTap: () => open(place),
  );
}
