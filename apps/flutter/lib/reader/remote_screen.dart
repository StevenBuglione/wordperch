import 'dart:async';
import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/api.dart';
import '../data/remote.dart';
import '../kit.dart';
import '../ui/glass_menu.dart';
import '../ui/haptics.dart';
import '../ui/leave_page.dart';
import '../ui/symbol_view.dart';
import '../ui/wp_glyph.dart';
import 'asking_page.dart';
import 'components.dart';
import 'composer/switch.dart';
import 'corners/icons.dart';
import 'corners/room.dart';
import 'corners/view_button.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'remote/bring.dart';
import 'remote/contents.dart';
import 'remote/desk.dart';
import 'remote/film.dart';
import 'remote/handed.dart';
import 'remote/look_up.dart';
import 'remote/note.dart';
import 'remote/pad.dart';
import 'remote/parts.dart';
import 'remote/passage.dart';
import 'remote/quiet.dart';
import 'remote/room.dart';
import 'remote/talk.dart';
import 'remote/typing.dart';
import 'watch/open.dart' show watchHere;

void showRemote(
  BuildContext context,
  LibrarySession session,
  String id,
  String name, {
  RemoteHanded? ask,
}) {
  unawaited(
    showPage<void>(
      context,
      RemoteScreen(session, id, name, ask: ask),
      location: ReaderLocation(['remote', id], 'Remote'),
    ),
  );
}

class RemoteScreen extends StatefulWidget {
  const RemoteScreen(this.session, this.id, this.name, {this.ask, super.key});
  final LibrarySession session;
  final String id, name;
  final RemoteHanded? ask;
  @override
  State<RemoteScreen> createState() => _RemoteScreenState();
}

class _RemoteScreenState extends State<RemoteScreen> {
  late final desk = RemoteDesk(widget.session, widget.id)..addListener(_heard);
  late final _passage = TvPassage(widget.session);
  bool _follows = false, _pad = false;
  late RemoteHanded? _asked = widget.ask;
  late String? _askedAt = _bookOnTv;

  String? get _bookOnTv => desk.now?.data['bookId'] as String?;

  LibrarySession get session => widget.session;
  String get name => desk.now?.name ?? widget.name;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => _follow());
  }

  @override
  void dispose() {
    desk
      ..removeListener(_heard)
      ..dispose();
    _passage.dispose();
    super.dispose();
  }

  void _turn() {
    setState(() => _follows = !_follows);
    if (_follows) _passage.follow(desk.now);
  }

  void _takeChat(RemoteHanded chat) {
    tookHanded(session, desk.id, chat.id);
    desk.keepPrivate(on: false);
    setState(() {
      _asked = chat;
      _askedAt = _bookOnTv;
    });
  }

  void _follow() {
    if (!mounted) return;
    if (_asked != null && _askedAt != _bookOnTv) {
      setState(() => _asked = null);
    }
    final offer = desk.now?.handoff;
    if (offer?.kind == 'chat' &&
        !desk.occupied &&
        ModalRoute.of(context)?.isCurrent == true &&
        !session.tvOffer.declined(offer!.id)) {
      _takeChat(offer);
    }
  }

  void _heard() {
    _follow();
    if (_follows) _passage.follow(desk.now);
    final trouble = desk.takeTrouble();
    if (trouble == null || !mounted) return;
    Haptics.warning();
    toast(context, _said(trouble));
  }

  String _said(ApiFailure trouble) => switch (trouble.code) {
    'display_not_reading' => context.words.tvRemoteNotReading(name),
    'display_cannot' ||
    'display_field_closed' => context.words.remoteCannot(name),
    _ => humanError(trouble),
  };

  Future<void> _here() async {
    Haptics.open();
    final open = await desk.bringHere();
    if (open == null || !mounted) return;
    leavePage(context);
    open();
  }

  Future<void> _watchHere() async {
    Haptics.open();
    final film = await desk.leaveFilm();
    if (film == null || !mounted) return;
    final root = Navigator.of(context, rootNavigator: true);
    leavePage(context);
    await watchHere(root.context, session, film, session.readBook ?? (_) {});
  }

  Future<void> _contents(RemoteNow now) async {
    final place = await showTvContents(
      context,
      session,
      now.book,
      section: now.section ?? 0,
      offset: now.offset ?? 0,
    );
    if (place != null && mounted) desk.goTo(place.href, place.offset);
  }

  void _ask(RemoteNow now) => unawaited(
    showPage<void>(
      context,
      askingPage(context, session, context.words.appTabAsk, book: now.book),
    ),
  );

  Future<void> _more(BuildContext anchor, RemoteNow now) async {
    final w = context.words;
    final chosen = await showGlassMenu<VoidCallback>(
      anchor,
      dismiss: w.commonClose,
      items: [
        if (now.can('place'))
          GlassMenuItem(
            () => unawaited(_contents(now)),
            w.readerContents,
            CornerIcons.contents,
          ),
        if (now.can('size')) ...[
          GlassMenuItem(
            () => unawaited(desk.send('size:up')),
            w.remoteLargerText,
            Icons.add,
          ),
          GlassMenuItem(
            () => unawaited(desk.send('size:down')),
            w.remoteSmallerText,
            Icons.remove,
          ),
        ],
        if (now.anchored)
          GlassMenuItem(
            () => unawaited(showTvNote(context, session, now)),
            w.tvRemoteSaveNote,
            CornerIcons.notebook,
          ),
        if (session.reader.canAsk && !newChatOn(context))
          GlassMenuItem(() => _ask(now), w.tvRemoteAsk, CornerIcons.ask),
      ],
    );
    if (mounted) chosen?.call();
  }

  Future<void> _pick(BuildContext anchor, List<RemoteNow> tvs) async {
    final chosen = await showGlassMenu<String>(
      anchor,
      dismiss: context.words.commonClose,
      heading: context.words.remoteChooseTv,
      origin: AlignmentDirectional.topCenter,
      items: [
        for (final tv in tvs)
          GlassMenuItem(
            tv.id,
            tv.name,
            Icons.tv,
            checked: tv.id == desk.id,
            detail: tv.reading
                ? tv.book.title
                : tv.film?.series ?? tv.film?.title,
          ),
      ],
    );
    if (chosen == null || !mounted) return;
    Haptics.set();
    desk.turnTo(chosen);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([desk, session.tvs, session.tvOffer]),
    builder: (context, _) {
      final now = desk.now;
      final reading = now != null && now.reading, film = now?.film;
      return Scaffold(
        backgroundColor: Tones.of(context).canvas,
        resizeToAvoidBottomInset: false,
        body: film != null
            ? RemoteFilmLight(
                session,
                film,
                Builder(builder: (context) => _page(context, now)),
              )
            : RemoteLight(
                session,
                reading ? now.book : null,
                Builder(builder: (context) => _page(context, now)),
              ),
      );
    },
  );

  Widget _page(BuildContext context, RemoteNow? now) {
    final room = CornerRoom.of(context), w = context.words;
    final reading = now != null && now.reading;
    final field = now?.field, way = desk.way;
    final keys = MediaQuery.viewInsetsOf(context).bottom, typing = keys > 0;
    final asks =
        session.reader.canAsk &&
        !session.offline &&
        newChatOn(context) &&
        now != null &&
        now.live &&
        now.film == null &&
        field == null;
    final lift = asks
        ? RemoteTalk.foot(context) + RemoteTalk.room(desk) - room.foot
        : 0.0;
    final below = !reading || field != null
        ? null
        : RemoteRoom(
            room,
            lift: lift,
            turns: now.can('mode') && way != null,
            paced: now.can('speed') && now.speed != null,
            pressed: desk.presses,
            marked: now.can('bookmark'),
          );
    return GlassGroup(
      child: Stack(
        fit: StackFit.expand,
        children: [
          Positioned(
            left: 0,
            right: 0,
            top: room.top,
            bottom: math.max(below?.bottom ?? room.foot + lift, keys + 12),
            child: Column(
              children: [
                if (now case RemoteNow(
                  :final handoff?,
                ) when now.live && !session.tvOffer.declined(handoff.id))
                  Padding(
                    padding: const EdgeInsets.fromLTRB(16, 4, 16, 12),
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 455),
                      child: HandedCard(
                        session,
                        now,
                        take: handoff.kind == 'chat'
                            ? () => _takeChat(handoff)
                            : null,
                      ),
                    ),
                  ),
                Expanded(
                  child: Center(
                    child: field != null
                        ? _typing(field)
                        : now?.film != null
                        ? RemoteFilm(
                            session,
                            desk,
                            now!,
                            now.film!,
                            here: () => unawaited(_watchHere()),
                          )
                        : reading && _pad
                        ? _keys(context, now)
                        : reading
                        ? _reading(context, now)
                        : RemoteQuiet(session, desk, name),
                  ),
                ),
              ],
            ),
          ),
          Positioned.fromRect(
            rect: room.close,
            child: GlassSurface(
              child: Press(
                w.commonClose,
                () => Navigator.maybePop(context),
                const CornerSymbol(WpSymbol.close),
                feel: true,
              ),
            ),
          ),
          Positioned(
            left: (room.screen.width - room.topWidth) / 2,
            width: room.topWidth,
            top: room.close.top,
            height: CornerRoom.size,
            child: Center(child: _named(context)),
          ),
          if (reading && field == null) ...[
            Positioned.fromRect(
              rect: room.bookmark,
              child: Builder(
                builder: (anchor) => GlassSurface(
                  child: Press(
                    w.readerChromeMore,
                    () => unawaited(_more(anchor, now)),
                    const CornerSymbol(WpSymbol.more),
                    menu: true,
                    feel: true,
                  ),
                ),
              ),
            ),
          ],
          if (below != null && !typing) ..._row(context, now!, below),
          if (asks)
            Positioned.fill(
              key: ValueKey((desk.id, _asked?.id, _bookOnTv)),
              child: RemoteTalk(
                session,
                reading ? now.book : null,
                desk,
                asked: _asked,
              ),
            ),
        ],
      ),
    );
  }

  List<Widget> _row(BuildContext context, RemoteNow now, RemoteRoom at) {
    final w = context.words;
    return [
      if (!at.speed.isEmpty)
        Positioned.fromRect(rect: at.speed, child: RemotePace(desk, now)),
      if (!at.pad.isEmpty)
        Positioned.fromRect(
          rect: at.pad,
          child: GlassSurface(
            child: Press(_pad ? w.withTvRemoteClose : w.withTvRemote, () {
              Haptics.set();
              setState(() => _pad = !_pad);
            }, CornerSymbol(_pad ? WpSymbol.close : WpSymbol.remote)),
          ),
        ),
      if (!at.mark.isEmpty)
        Positioned.fromRect(
          rect: at.mark,
          child: GlassSurface(
            child: Press(
              now.bookmarked ? w.readerRemoveBookmark : w.clientAddBookmark,
              () {
                Haptics.set();
                desk.bookmark();
              },
              CornerBookmark(set: now.bookmarked),
            ),
          ),
        ),
      Positioned.fromRect(
        rect: at.bring,
        child: Center(
          child: BringHere(leaving: desk.leaving, () => unawaited(_here())),
        ),
      ),
      if (desk.way case final way? when !at.view.isEmpty)
        ViewButton(way: way, home: at.view.center, choose: desk.choose),
    ];
  }

  Widget _named(BuildContext context) {
    final tones = Tones.of(context);
    final others = session.tvs.on.toList();
    final several = others.any((tv) => tv.id != desk.id);
    final face = Padding(
      padding: const EdgeInsets.symmetric(horizontal: 14),
      child: MediaQuery.withClampedTextScaling(
        maxScaleFactor: 1.5,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            WpGlyph(Icons.tv, size: 18, color: tones.secondary),
            const SizedBox(width: 8),
            Flexible(
              child: Text(
                name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: type(17, weight: FontWeight.w600, color: tones.ink),
              ),
            ),
            if (several) ...[
              const SizedBox(width: 4),
              WpGlyph(Icons.expand_more, size: 18, color: tones.secondary),
            ],
          ],
        ),
      ),
    );
    if (!several) return Semantics(header: true, child: face);
    return Builder(
      builder: (anchor) => GlassSurface(
        child: Press(
          '$name. ${context.words.remoteChooseTv}',
          () => unawaited(_pick(anchor, others)),
          SizedBox(height: CornerRoom.size, child: face),
          menu: true,
          feel: true,
        ),
      ),
    );
  }

  Widget _typing(RemoteTyping field) => SingleChildScrollView(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 455),
      child: TypeOnTv(desk, field, key: ValueKey((desk.id, field.id))),
    ),
  );

  Widget _reading(BuildContext context, RemoteNow now) => LayoutBuilder(
    builder: (context, box) {
      final wide = box.maxHeight < 420 && box.maxWidth > 530;
      final scale = MediaQuery.textScalerOf(context).scale(1);
      final words = now.heard;
      final heard = !wide && !_follows && words.isNotEmpty;
      final rest = 92 + (58 + (heard ? 82 : 0)) * scale + (heard ? 62 : 48);
      final height = wide
          ? box.maxHeight * .86
          : math.max(
              120.0,
              math.min(box.maxHeight - rest, _follows ? 460.0 : 360.0),
            );
      final stage = ListenableBuilder(
        listenable: _passage,
        builder: (context, _) => RemoteStage(
          session,
          now.book,
          now.passage,
          height: height,
          reads: _follows,
          turn: _turn,
          lines: _passage.lines,
          look: (word) => lookUpOnTv(context, desk, _passage, word),
        ),
      );
      final below = Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _titles(context, now),
          if (heard) ...[const SizedBox(height: 14), _heardNow(words)],
          const SizedBox(height: 18),
          SizedBox(height: 92, child: RemoteTransport(desk, now)),
        ],
      );
      return SingleChildScrollView(
        padding: const EdgeInsets.symmetric(horizontal: 26),
        child: wide
            ? Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  SizedBox(
                    width: math.min(box.maxWidth * .36, 280),
                    child: stage,
                  ),
                  SizedBox(width: box.maxWidth * .045),
                  SizedBox(
                    width: math.min(348, box.maxWidth * .46),
                    child: below,
                  ),
                ],
              )
            : ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 455),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [stage, const SizedBox(height: 22), below],
                ),
              ),
      );
    },
  );

  Widget _keys(BuildContext context, RemoteNow now) => SingleChildScrollView(
    padding: const EdgeInsets.symmetric(horizontal: 26),
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 455),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          _titles(context, now),
          const SizedBox(height: 26),
          RemotePad(desk),
        ],
      ),
    ),
  );

  Widget _heardNow(String words) => Press(
    '${context.words.tvRemoteOnTvNow}. $words',
    _turn,
    SizedBox(
      width: double.infinity,
      height: MediaQuery.textScalerOf(context).scale(18) * 1.45 * 3,
      child: Text(
        words,
        maxLines: 3,
        overflow: TextOverflow.ellipsis,
        style: type(
          18,
          book: true,
          height: 1.45,
          color: Tones.of(context).ink.withValues(alpha: .86),
        ),
      ),
    ),
    grow: false,
    radius: 8,
    feel: true,
  );

  Widget _titles(BuildContext context, RemoteNow now) {
    final w = context.words, tones = Tones.of(context);
    final under = [
      ?now.chapter,
      if (now.percent case final percent?) w.remotePercent(percent),
    ].join(' · ');
    final chooses = now.can('place');
    final said = SizedBox(
      width: double.infinity,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            now.book.title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: type(20, weight: FontWeight.w600, color: tones.ink),
          ),
          if (under.isNotEmpty)
            Row(
              children: [
                Flexible(
                  child: Text(
                    under,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: type(18, color: tones.ink.withValues(alpha: .77)),
                  ),
                ),
                if (chooses)
                  WpGlyph(
                    Icons.chevron_right,
                    size: 18,
                    color: tones.ink.withValues(alpha: .77),
                  ),
              ],
            ),
        ],
      ),
    );
    if (!chooses) return said;
    return Press(
      '${now.book.title}. $under. ${w.readerContents}',
      () => unawaited(_contents(now)),
      said,
      grow: false,
      radius: 8,
      feel: true,
    );
  }
}
