import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/catalog.dart';
import '../../domain/chat_projects.dart';
import '../../domain/chat_shelf.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/leave_page.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../keeps_draft.dart';
import '../library_session.dart';
import '../settings/form_sheet.dart';
import 'cover.dart';

Color markOn(Tones tone) =>
    tone == Tones.paper ? Colors.white : const Color(0xff101012);

typedef SaveProject =
    Future<ChatProject> Function(String name, String goal, List<String> books);

Future<ChatProject?> showProjectSheet(
  BuildContext context,
  LibrarySession session,
  SaveProject save, {
  ChatProject? project,
  String name = '',
  List<ChatVolume> books = const [],
}) => showReaderSheet<ChatProject>(
  context: context,
  backgroundColor: Colors.transparent,
  constraints: const BoxConstraints(maxWidth: 680),
  barrierColor: const Color(0x52000000),
  builder: (context) => Padding(
    padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
    child: DraggableScrollableSheet(
      expand: false,
      snap: true,
      minChildSize: .72,
      initialChildSize: .98,
      maxChildSize: .98,
      builder: (context, scroll) => SheetFace(
        color: Tones.of(context).raised,
        shape: const RoundedRectangleBorder(
          borderRadius: BorderRadius.vertical(
            top: Radius.circular(UiCorner.sheet),
          ),
        ),
        child: ProjectForm(
          session,
          save,
          scroll,
          fresh: project == null,
          name: project?.name ?? name,
          goal: project?.goal ?? '',
          books: project?.volumes ?? books,
        ),
      ),
    ),
  ),
);

class ProjectForm extends StatefulWidget {
  const ProjectForm(
    this.session,
    this.save,
    this.scroll, {
    required this.fresh,
    required this.name,
    required this.goal,
    required this.books,
    super.key,
  });
  final LibrarySession session;
  final SaveProject save;
  final ScrollController scroll;
  final bool fresh;
  final String name, goal;
  final List<ChatVolume> books;

  @override
  State<ProjectForm> createState() => _ProjectFormState();
}

class _ProjectFormState extends State<ProjectForm> {
  late final name = TextEditingController(
    text: widget.name.characters.take(ChatProject.longestName).string,
  );
  late final goal = TextEditingController(text: widget.goal);
  final find = TextEditingController();
  late final chosen = [...widget.books.take(ChatProject.mostBooks)];
  late final _first = [...chosen];
  List<ChatVolume> found = const [];
  Timer? _soon;
  int _asked = 0;
  bool saving = false;

  @override
  void initState() {
    super.initState();
    name.addListener(_changed);
    unawaited(_look(''));
  }

  @override
  void dispose() {
    _soon?.cancel();
    name.dispose();
    goal.dispose();
    find.dispose();
    super.dispose();
  }

  void _changed() => setState(() {});

  Future<void> _look(String words) async {
    final turn = ++_asked;
    try {
      final List<CatalogBook> books;
      if (words.isEmpty) {
        final home = await widget.session.home;
        books = [
          ?home.featured,
          ...home.reading,
          ...home.titles,
          ...home.upNext,
        ];
      } else {
        final hits = await widget.session.browse.search(words);
        books = [?hits.top, ...hits.books];
      }
      if (!mounted || turn != _asked) return;
      final seen = <String>{};
      setState(
        () => found = [
          for (final book in books)
            if (seen.add(book.id)) (id: book.id, title: book.title),
        ],
      );
    } on Object catch (error) {
      if (mounted && turn == _asked) toast(context, humanError(error));
    }
  }

  void _typed(String words) {
    _soon?.cancel();
    _soon = Timer(
      const Duration(milliseconds: 200),
      () => unawaited(_look(words.trim())),
    );
  }

  void _tap(ChatVolume book) {
    final held = chosen.indexWhere((other) => other.id == book.id);
    if (held < 0 && chosen.length >= ChatProject.mostBooks) {
      return toast(context, context.words.aiProjectLimit);
    }
    Haptics.set();
    setState(() => held < 0 ? chosen.add(book) : chosen.removeAt(held));
  }

  bool get _ready =>
      name.text.trim().isNotEmpty &&
      (chosen.isNotEmpty || !widget.fresh) &&
      !saving;

  Future<void> _save() async {
    if (!_ready) return;
    setState(() => saving = true);
    try {
      final saved = await widget.save(name.text.trim(), goal.text.trim(), [
        for (final book in chosen) book.id!,
      ]);
      if (mounted) leavePage(context, saved);
    } on Object catch (error) {
      if (!mounted) return;
      setState(() => saving = false);
      toast(context, humanError(error));
    }
  }

  List<ChatVolume> get _shown {
    if (find.text.trim().isNotEmpty) return found;
    final first = {for (final book in _first) book.id};
    return [
      ..._first,
      for (final book in chosen)
        if (!first.contains(book.id) &&
            !found.any((other) => other.id == book.id))
          book,
      for (final book in found)
        if (!first.contains(book.id)) book,
    ];
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final foot = MediaQuery.viewPaddingOf(context).bottom;
    final books = _shown;
    return KeepsDraft(
      [name, goal],
      busy: saving,
      child: Column(
        children: [
          const SheetGrip(),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 14),
            child: Row(
              children: [
                circle(
                  w.commonClose,
                  Icons.close_rounded,
                  () => Navigator.pop(context),
                ),
                Expanded(
                  child: BarTitle(
                    text(
                      widget.fresh ? w.aiProjectNew : w.aiProjectEdit,
                      18,
                      bold: true,
                      lines: 2,
                      align: TextAlign.center,
                      phone: PhoneText.body,
                    ),
                  ),
                ),
                FormAction(
                  widget.fresh ? w.aiProjectMake : w.commonSave,
                  _ready ? () => unawaited(_save()) : null,
                ),
              ],
            ),
          ),
          Expanded(
            child: CustomScrollView(
              controller: widget.scroll,
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              slivers: [
                SliverPadding(
                  padding: const EdgeInsets.fromLTRB(20, 8, 20, 0),
                  sliver: SliverList.list(
                    children: [
                      AnimatedSize(
                        duration: motion(context, 260),
                        curve: curve,
                        child: chosen.isEmpty
                            ? const SizedBox(width: double.infinity)
                            : Padding(
                                padding: const EdgeInsets.only(bottom: 18),
                                child: Center(
                                  child: CoverSpread(
                                    widget.session,
                                    chosen,
                                    92,
                                  ),
                                ),
                              ),
                      ),
                      _Line(
                        name,
                        w.aiProjectName,
                        limit: ChatProject.longestName,
                        size: 22,
                        weight: FontWeight.w600,
                        autofocus: widget.fresh && widget.name.isEmpty,
                      ),
                      gap(10),
                      _Line(
                        goal,
                        w.aiProjectGoal,
                        limit: ChatProject.longestGoal,
                        lines: 3,
                      ),
                      gap(26),
                      Semantics(
                        header: true,
                        child: text(
                          w.aiProjectBooks,
                          22,
                          bold: true,
                          tracking: -.6,
                          phone: PhoneText.heading,
                        ),
                      ),
                      gap(10),
                      _Line(
                        find,
                        w.aiProjectFindBook,
                        limit: 200,
                        icon: Icons.search,
                        changed: _typed,
                      ),
                      gap(18),
                    ],
                  ),
                ),
                SliverPadding(
                  padding: EdgeInsets.fromLTRB(20, 0, 20, 28 + foot),
                  sliver: SliverLayoutBuilder(
                    builder: (context, box) {
                      final across = (box.crossAxisExtent / 118).floor().clamp(
                        2,
                        6,
                      );
                      final width =
                          (box.crossAxisExtent - 16 * (across - 1)) / across;
                      final words =
                          MediaQuery.textScalerOf(context).scale(14) * 1.25 * 2;
                      return SliverGrid.builder(
                        gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
                          crossAxisCount: across,
                          crossAxisSpacing: 16,
                          mainAxisSpacing: 18,
                          mainAxisExtent: width * jacket + 9 + words,
                        ),
                        itemCount: books.length,
                        itemBuilder: (context, i) => _Pick(
                          widget.session,
                          books[i],
                          width,
                          picked: chosen.any((book) => book.id == books[i].id),
                          tap: () => _tap(books[i]),
                        ),
                      );
                    },
                  ),
                ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Line extends StatelessWidget {
  const _Line(
    this.field,
    this.hint, {
    required this.limit,
    this.size = 17,
    this.weight = FontWeight.w400,
    this.lines = 1,
    this.icon,
    this.changed,
    this.autofocus = false,
  });
  final TextEditingController field;
  final String hint;
  final int limit, lines;
  final double size;
  final FontWeight weight;
  final IconData? icon;
  final ValueChanged<String>? changed;
  final bool autofocus;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final (plain, whole) = lines == 1 ? hinted(context, hint) : (hint, null);
    return TextField(
      controller: field,
      autofocus: autofocus,
      minLines: 1,
      maxLines: lines,
      maxLength: limit,
      onChanged: changed,
      textInputAction: TextInputAction.done,
      textCapitalization: TextCapitalization.sentences,
      style: type(size, color: tone.ink, weight: weight, height: 1.3),
      cursorColor: tone.accent,
      decoration: InputDecoration(
        hintText: plain,
        hint: whole,
        counterText: '',
        filled: true,
        fillColor: tone.control,
        prefixIcon: icon == null
            ? null
            : WpGlyph(icon!, size: 20, color: tone.secondary),
        contentPadding: const EdgeInsets.symmetric(
          horizontal: 16,
          vertical: 14,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(16),
          borderSide: BorderSide.none,
        ),
      ),
    );
  }
}

class _Pick extends StatelessWidget {
  const _Pick(
    this.session,
    this.book,
    this.width, {
    required this.picked,
    required this.tap,
  });
  final LibrarySession session;
  final ChatVolume book;
  final double width;
  final bool picked;
  final VoidCallback tap;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    return Semantics(
      selected: picked,
      child: Press(
        book.title,
        tap,
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              width: width,
              height: width * jacket,
              child: Stack(
                clipBehavior: Clip.none,
                alignment: Alignment.bottomCenter,
                children: [
                  AnimatedScale(
                    scale: picked ? .92 : 1,
                    duration: motion(context, 200),
                    curve: curve,
                    child: ChatCover(session, book, width),
                  ),
                  Positioned(
                    right: 4,
                    bottom: 4,
                    child: AnimatedScale(
                      scale: picked ? 1 : 0,
                      duration: motion(context, 200),
                      curve: curve,
                      child: Container(
                        width: 28,
                        height: 28,
                        alignment: Alignment.center,
                        decoration: BoxDecoration(
                          color: tone.accent,
                          shape: BoxShape.circle,
                          border: Border.all(color: tone.raised, width: 2),
                        ),
                        child: WpGlyph(
                          Icons.check,
                          size: 16,
                          color: markOn(tone),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
            gap(9),
            text(
              book.title,
              14,
              lines: 2,
              height: 1.2,
              color: picked ? tone.ink : tone.coverCaption,
              phone: PhoneText.note,
            ),
          ],
        ),
        grow: false,
        radius: 8,
      ),
    );
  }
}
