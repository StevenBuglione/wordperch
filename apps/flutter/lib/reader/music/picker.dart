import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/heard_focus.dart';
import '../../ui/hint_ink.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_segments.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/whole_label.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../owner_page.dart' if (dart.library.js_interop) '../owner_web.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/phone_switch.dart';
import '../settings/route.dart';
import '../wide/library.dart';
import 'album.dart';
import 'chapters.dart';
import 'cover.dart';
import 'desk.dart';
import 'mark.dart';
import 'rows.dart';

Future<void> openMusic(
  BuildContext context,
  LibrarySession session,
  BookChoices choices,
) => showReaderSheet<void>(
  context: context,
  backgroundColor: Colors.transparent,
  constraints: const BoxConstraints(),
  timing: SheetMotion.form,
  builder: (sheet) => settingsBounds(
    Navigator(
      onGenerateRoute: (_) => SettingsDetail<void>(
        sheet: false,
        reduced: true,
        builder: (_) =>
            MusicPicker(session, choices, close: () => Navigator.pop(sheet)),
      ),
    ),
  ),
);

typedef PickMusic = Future<void> Function(MusicSource source, MusicItem item);

class MusicPicker extends StatefulWidget {
  const MusicPicker(
    this.session,
    this.choices, {
    this.pick,
    this.purpose,
    this.close,
    super.key,
  });
  final LibrarySession session;
  final BookChoices choices;
  final VoidCallback? close;
  final Worded? purpose;
  final PickMusic? pick;

  @override
  State<MusicPicker> createState() => _MusicPickerState();
}

class _MusicPickerState extends State<MusicPicker> {
  static const _typing = Duration(milliseconds: 280);
  late final search = TextEditingController()..addListener(typed);
  final focus = FocusNode();
  final lists = <(String, MusicItemKind), _Listing>{};
  _Listing? found;
  Timer? typing;
  String asked = '';
  String? sourceId;
  MusicItemKind? shelf;
  bool owner = false;

  MusicDesk get desk => widget.session.music;
  BookChoices get choices => widget.choices;
  String get wanted => search.text.trim();

  @override
  void initState() {
    super.initState();
    unawaited(desk.refresh());
    if (choices.music == null) choices.load().ignore();
    unawaited(
      widget.session.admin.then((value) {
        if (mounted) setState(() => owner = value);
      }),
    );
  }

  @override
  void dispose() {
    typing?.cancel();
    search.dispose();
    focus.dispose();
    for (final list in [...lists.values, ?found]) {
      list.dispose();
    }
    super.dispose();
  }

  MusicSource? get source =>
      desk.source(sourceId) ??
      desk.source(choices.music?.book?.source) ??
      desk.sources.firstOrNull;

  List<MusicItemKind> shelves(MusicSource source) => [
    for (final kind in const [
      MusicItemKind.album,
      MusicItemKind.playlist,
      MusicItemKind.track,
    ])
      if (listed(source.can, kind)) kind,
  ];

  _Listing listing(MusicSource source, MusicItemKind kind) =>
      lists[(source.id, kind)] ??= _Listing(
        (cursor) => desk.shelf.of(source.id, kind, cursor: cursor),
      );

  void typed() {
    setState(() {});
    typing?.cancel();
    if (wanted == asked) return;
    typing = Timer(wanted.isEmpty ? Duration.zero : _typing, look);
  }

  void look() {
    final source = this.source, words = wanted;
    asked = words;
    final old = found;
    setState(
      () => found = words.isEmpty || source == null
          ? null
          : (_Listing(
              (cursor) => desk.shelf.search(source.id, words, cursor: cursor),
            )),
    );
    WidgetsBinding.instance.addPostFrameCallback((_) => old?.dispose());
  }

  Future<void> open(MusicSource source, MusicItem item) async {
    final pick = widget.pick;
    final done = await openInside<bool>(
      context,
      AlbumPage(
        desk,
        source,
        item,
        purpose: widget.purpose ?? (w) => w.musicUseBook,
        chosen: pick == null && isChosen(source, item),
        choose: () =>
            pick == null ? choices.use(source, item) : pick(source, item),
      ),
    );
    if (done == true && pick != null && mounted) leavePage(context);
  }

  bool isChosen(MusicSource source, MusicItem item) {
    final book = choices.music?.book;
    return book?.source == source.id && book?.item == item.id;
  }

  bool scrolled(ScrollNotification e) {
    if (e.depth == 0 && e.metrics.extentAfter < 800) {
      if (shown case final list?) unawaited(list.more());
    }
    return false;
  }

  _Listing? get shown {
    if (found case final list?) return list;
    final source = this.source;
    if (source == null) return null;
    final kinds = shelves(source);
    if (kinds.isEmpty) return null;
    final kind = kinds.contains(shelf) ? shelf! : kinds.first;
    return listing(source, kind);
  }

  bool bare(MusicSource source) {
    final kinds = shelves(source);
    return kinds.every((kind) => listing(source, kind).empty);
  }

  Future<void> folders() async {
    await openInside<void>(
      context,
      OwnerPage(widget.session.access, reader: true, initial: 'music'),
    );
    if (!mounted) return;
    for (final list in lists.values) {
      list.dispose();
    }
    setState(lists.clear);
    await desk.refresh();
  }

  Listenable watched() {
    if (source case final source?) shelves(source).forEach(_ready(source));
    return Listenable.merge([desk, choices, ...lists.values, ?found]);
  }

  void Function(MusicItemKind kind) _ready(MusicSource source) =>
      (kind) => listing(source, kind);

  @override
  Widget build(BuildContext context) => Scaffold(
    backgroundColor: preferenceBackground(context, sheet: true),
    body: ListenableBuilder(
      listenable: watched(),
      builder: (context, _) {
        final w = context.words, source = this.source;
        final empty =
            source == null ||
            (wanted.isEmpty && (shown?.empty ?? true) && bare(source));
        return UnderHeading(
          SettingsHeading(
            widget.purpose == null ? w.musicTitle : w.musicChoose,
            leading: widget.close == null ? null : const SizedBox(width: 44),
            actions: [
              if (widget.close case final close?)
                GlassSurface(
                  child: circle(
                    w.commonClose,
                    Icons.close_rounded,
                    close,
                    flat: true,
                  ),
                ),
            ],
          ),
          empty
              ? _Empty(choose: owner ? folders : null)
              : NotificationListener<ScrollNotification>(
                  onNotification: scrolled,
                  child: CustomScrollView(
                    keyboardDismissBehavior:
                        ScrollViewKeyboardDismissBehavior.onDrag,
                    physics: const BouncingScrollPhysics(
                      parent: AlwaysScrollableScrollPhysics(),
                    ),
                    slivers: [
                      const SliverToBoxAdapter(child: HeadingRoom()),
                      SliverPadding(
                        padding: const EdgeInsets.fromLTRB(20, 8, 20, 0),
                        sliver: SliverToBoxAdapter(child: top(source)),
                      ),
                      SliverPadding(
                        padding: EdgeInsets.fromLTRB(
                          20,
                          0,
                          20,
                          28 + MediaQuery.paddingOf(context).bottom,
                        ),
                        sliver: contents(source),
                      ),
                    ],
                  ),
                ),
        );
      },
    ),
  );

  Widget top(MusicSource source) {
    final w = context.words, kinds = shelves(source);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.purpose == null && wanted.isEmpty)
          _Current(widget.session, choices, open: open),
        if (desk.sources.length > 1) ...[
          ReaderSegments<String>(
            values: {
              for (final source in desk.sources) source.id: source.name_,
            },
            selected: source.id,
            choose: (id) {
              setState(() => sourceId = id);
              if (wanted.isNotEmpty) look();
            },
          ),
          gap(14),
        ],
        if (source.can.searches) _SearchField(search, focus),
        if (wanted.isEmpty && kinds.length > 1) ...[
          gap(8),
          ReaderSegments<MusicItemKind>(
            values: {
              for (final kind in kinds)
                kind: switch (kind) {
                  MusicItemKind.album => w.musicAlbums,
                  MusicItemKind.playlist => w.musicPlaylists,
                  MusicItemKind.track => w.musicTracks,
                },
            },
            selected: kinds.contains(shelf) ? shelf! : kinds.first,
            choose: (value) => setState(() => shelf = value),
          ),
        ],
        gap(wanted.isEmpty ? 14 : 18),
      ],
    );
  }

  int coversAcross(BuildContext context, double width) {
    if (displayOf(context).roomy) return WideLibrary.across(context, width);
    return stacksRows(context) ? 1 : 2;
  }

  Widget covers(MusicSource source, List<MusicItem> items, int across) =>
      SliverList.builder(
        itemCount: (items.length / across).ceil(),
        itemBuilder: (_, row) => Padding(
          padding: const EdgeInsets.only(bottom: 20),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 16,
            children: [
              for (var at = row * across; at < (row + 1) * across; at++)
                Expanded(
                  child: at < items.length
                      ? _Album(
                          desk,
                          source,
                          items[at],
                          () => open(source, items[at]),
                          chosen:
                              widget.purpose == null &&
                              isChosen(source, items[at]),
                        )
                      : const SizedBox.shrink(),
                ),
            ],
          ),
        ),
      );

  Widget contents(MusicSource source) {
    final list = shown;
    if (list == null) return const SliverToBoxAdapter(child: SizedBox.shrink());
    final items = list.items;
    if (items.isEmpty) return SliverToBoxAdapter(child: nothing(list));
    final albums =
        found == null &&
        items.every((item) => item.kind == MusicItemKind.album);
    if (albums) {
      return SliverLayoutBuilder(
        builder: (context, box) =>
            covers(source, items, coversAcross(context, box.crossAxisExtent)),
      );
    }
    return SliverList.builder(
      itemCount: items.length,
      itemBuilder: (_, at) {
        final item = items[at];
        final next = at + 1 < items.length ? items[at + 1] : null;
        final last = next == null || next.kind != item.kind;
        final first = at == 0 || items[at - 1].kind != item.kind;
        final line = _line(source, item, divider: !last);
        if (found == null || !first) return line;
        final w = context.words;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              padding: EdgeInsets.only(top: at == 0 ? 6 : 24, bottom: 4),
              child: Semantics(
                header: true,
                child: text(
                  switch (item.kind) {
                    MusicItemKind.album => w.musicAlbums,
                    MusicItemKind.playlist => w.musicPlaylists,
                    MusicItemKind.track => w.musicTracks,
                  },
                  20,
                  bold: true,
                  tracking: -.4,
                ),
              ),
            ),
            line,
          ],
        );
      },
    );
  }

  Widget _line(MusicSource source, MusicItem item, {required bool divider}) {
    final about = item.details, seconds = about?.seconds ?? 0;
    final track = item.kind == MusicItemKind.track;
    final minutes = context.words.musicMinutes(
      (seconds / 60).round().clamp(1, 1 << 20),
    );
    final detail = [
      ?about?.artist,
      if (track) ?about?.album,
      if (item.kind == MusicItemKind.album) ?about?.year,
      if (item.kind == MusicItemKind.playlist && seconds > 0) minutes,
    ].join(' · ');
    return MusicLine(
      item.title,
      detail: detail.isEmpty ? null : detail,
      leading: item.kind == MusicItemKind.playlist && source.can.artwork
          ? PlaylistCover(desk, source.id, item, 52, key: ValueKey(item.id))
          : MusicCover(desk, source.id, item.id, item.title, 52),
      trailing: !track
          ? const Forward()
          : seconds > 0
          ? text(clock(seconds), 14, color: muted, phone: PhoneText.second)
          : null,
      divider: divider,
      onTap: () => open(source, item),
    );
  }

  Widget nothing(_Listing list) {
    if (list.failure case final problem?) {
      return Notice(musicError(context, problem), retry: list.more);
    }
    if (list.loading) {
      return const Padding(
        padding: EdgeInsets.only(top: 60),
        child: Center(child: CircularProgressIndicator.adaptive()),
      );
    }
    final w = context.words;
    return Padding(
      padding: const EdgeInsets.only(top: 48),
      child: text(
        found == null ? w.musicNothingHere : w.musicNothingCalled(asked),
        17,
        color: muted,
        align: TextAlign.center,
      ),
    );
  }
}

class _Listing extends ChangeNotifier {
  _Listing(this._load) {
    unawaited(more());
  }
  final Future<MusicPage> Function(String? cursor) _load;
  List<MusicItem> items = const [];
  String? _next;
  Object? failure;
  bool loading = false, _begun = false, _closed = false;

  bool get empty => _begun && !loading && failure == null && items.isEmpty;

  Future<void> more() async {
    if (loading || _closed || (_begun && _next == null && failure == null)) {
      return;
    }
    loading = _begun = true;
    final retry = failure != null;
    failure = null;
    if (retry) notifyListeners();
    try {
      final page = await _load(_next);
      items = [...items, ...page.items];
      _next = page.next;
    } on ApiFailure catch (e) {
      failure = e;
    }
    loading = false;
    if (!_closed) notifyListeners();
  }

  @override
  void dispose() {
    _closed = true;
    super.dispose();
  }
}

class _Current extends StatelessWidget {
  const _Current(this.session, this.choices, {required this.open});
  final LibrarySession session;
  final BookChoices choices;
  final void Function(MusicSource source, MusicItem item) open;

  Future<void> turn(BuildContext context, {required bool on}) async {
    try {
      await choices.turn(on: on);
    } on ApiFailure catch (e) {
      if (context.mounted) toast(context, musicError(context, e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, desk = session.music, music = choices.music;
    if (music == null) return const SizedBox.shrink();
    final own = music.chapters.length;
    final chosen = plays(music.book) ? music.book : null;
    final single = choices.edition != null && choices.chapters.length < 2;
    final rows = [
      if (chosen != null)
        MusicFacts(
          desk,
          chosen,
          (context, item) => Padding(
            padding: const EdgeInsets.symmetric(horizontal: 20),
            child: Row(
              children: [
                Expanded(
                  child: MusicLine(
                    chosen.title ?? w.musicTitle,
                    detail: [
                      if (!chosen.available)
                        w.musicMissing
                      else
                        ?item?.details?.artist,
                      if (!music.on) w.musicOff,
                    ].join(' · '),
                    leading: MusicCover.of(desk, chosen, 56),
                    strong: true,
                    divider: false,
                    onTap: () {
                      final source = desk.source(chosen.source);
                      if (source != null && item != null) open(source, item);
                    },
                  ),
                ),
                gap(10),
                Semantics(
                  container: true,
                  label: w.musicInThisReading,
                  toggled: music.on,
                  onTap: () => turn(context, on: !music.on),

                  child: HeardFocus(
                    child: PhoneSwitch(
                      music.on,
                      (value) => turn(context, on: value),
                    ),
                  ),
                ),
              ],
            ),
          ),
        )
      else if (own > 0)
        PhoneToggle(
          w.musicInThisReading,
          music.on,
          (value) => turn(context, on: value),
        ),
      if (!single)
        PhoneRow(
          w.musicSomeChapters,
          subtitle: own == 0 ? null : w.musicChaptersOwn(own, own),
          onTap: () =>
              openInside<void>(context, ChaptersPage(session, choices)),
        ),
    ];
    return rows.isEmpty
        ? const SizedBox.shrink()
        : PhoneGroup(rows, elevated: true);
  }
}

class _SearchField extends StatelessWidget {
  const _SearchField(this.controller, this.focus);
  final TextEditingController controller;
  final FocusNode focus;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    const round = OutlineInputBorder(
      borderSide: BorderSide.none,
      borderRadius: BorderRadius.all(Radius.circular(40)),
    );
    final look = type(17, color: hintInk(context), tracking: -.2);
    final (hint, whole) = WholeLabel.of(
      context,
      context.words.musicSearch,
      look,
    );
    return TextField(
      controller: controller,
      focusNode: focus,
      autocorrect: false,
      textInputAction: TextInputAction.search,
      style: type(17, color: tones.ink, tracking: -.2, optical: true),
      decoration: InputDecoration(
        filled: true,
        fillColor: preferenceSurface(context, elevated: true),
        isDense: true,
        hintText: hint,
        hint: whole,
        hintStyle: look,
        hintMaxLines: 1,
        prefixIcon: WpGlyph(Icons.search, size: 21, color: tones.secondary),
        prefixIconConstraints: const BoxConstraints(
          minWidth: 48,
          minHeight: 48,
        ),
        suffixIcon: controller.text.isEmpty
            ? null
            : circle(
                context.words.notesClearSearch,
                Icons.cancel,
                controller.clear,
                flat: true,
                tint: tones.secondary,
              ),
        contentPadding: const EdgeInsets.symmetric(vertical: 14),
        border: round,
        enabledBorder: round,
        focusedBorder: round,
      ),
    );
  }
}

class _Album extends StatelessWidget {
  const _Album(
    this.desk,
    this.source,
    this.album,
    this.open, {
    required this.chosen,
  });
  final MusicDesk desk;
  final MusicSource source;
  final MusicItem album;
  final VoidCallback open;
  final bool chosen;

  @override
  Widget build(BuildContext context) {
    final artist = album.details?.artist;
    return LayoutBuilder(
      builder: (context, box) => Press(
        [
          album.title,
          ?artist,
          if (chosen) context.words.musicInBook,
        ].join(', '),
        open,
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            MusicCover(desk, source.id, album.id, album.title, box.maxWidth),
            gap(8),
            Row(
              children: [
                Flexible(
                  child: text(
                    album.title,
                    16,
                    lines: stacksRows(context) ? null : 2,
                    weight: FontWeight.w500,
                    tracking: -.2,
                    phone: PhoneText.body,
                  ),
                ),
                if (chosen) ...[
                  gap(5),
                  WpGlyph(
                    Icons.check,
                    size: 16,
                    color: Tones.of(context).accent,
                  ),
                ],
              ],
            ),
            if (artist != null)
              text(
                artist,
                14,
                lines: stacksRows(context) ? null : 2,
                color: muted,
                tracking: -.1,
                phone: PhoneText.second,
              ),
          ],
        ),
        grow: false,
        radius: onPhone(context, UiCorner.cell, 14),
      ),
    );
  }
}

class _Empty extends StatelessWidget {
  const _Empty({this.choose});
  final VoidCallback? choose;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return Center(
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(36, 90, 36, 120),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            MarkGlyph(Mark.note, size: 52, color: Tones.of(context).secondary),
            gap(18),
            text(
              w.musicNone,
              24,
              weight: FontWeight.w700,
              tracking: -.5,
              align: TextAlign.center,
              phone: PhoneText.heading,
            ),
            gap(8),
            text(
              choose != null ? w.musicNoneOwner : w.musicNoneReader,
              16,
              color: muted,
              height: 1.35,
              align: TextAlign.center,
              phone: PhoneText.second,
            ),
            if (choose case final choose?) ...[
              gap(26),
              action(
                w.musicChooseFolders,
                null,
                choose,
                primary: true,
                prominent: true,
                size: 50,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
