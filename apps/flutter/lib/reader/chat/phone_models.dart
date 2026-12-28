import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../data/conversations.dart';
import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'chat_words.dart';
import 'model_line.dart';

sealed class _Item {
  const _Item();
}

class _Line extends _Item {
  const _Line(this.line, {required this.first, required this.last});
  final MenuLine line;
  final bool first, last;
}

class _Note extends _Item {
  const _Note(this.account);
  final ModelAccount account;
}

class _Connect extends _Item {
  const _Connect();
}

bool _row(MenuLine? line) => line is PickLine || line is MoreLine;

List<_Item> _items(List<MenuLine> lines, {required bool connect}) {
  final items = <_Item>[];
  ModelAccount? open;
  void close() {
    if (open case final account?) items.add(_Note(account));
    open = null;
  }

  for (final (i, line) in lines.indexed) {
    if (line is AccountLine) {
      close();
      open = line.account;
    }
    items.add(
      _Line(
        line,
        first: i == 0 || !_row(lines[i - 1]),
        last: i == lines.length - 1 || !_row(lines[i + 1]),
      ),
    );
  }
  close();
  return [...items, if (connect) const _Connect()];
}

String _sentence(String line) =>
    line.isEmpty || RegExp(r'[.!?]$').hasMatch(line) ? line : '$line.';

class PhoneModels extends StatefulWidget {
  const PhoneModels(
    this.remote,
    this.current, {
    required this.loaded,
    required this.scroll,
    this.connect,
    super.key,
  });
  final Conversations remote;
  final ModelId? current;
  final ScrollController scroll;
  final ValueChanged<ChatModels> loaded;
  final VoidCallback? connect;
  @override
  State<PhoneModels> createState() => _PhoneModelsState();
}

class _PhoneModelsState extends State<PhoneModels> {
  late Future<ChatModels> request = load();
  final opened = <String>{};
  bool writing = false;
  String query = '';

  Future<ChatModels> load() async {
    final result = await widget.remote.models();
    if (mounted) widget.loaded(result);
    return result;
  }

  Future<void> star(ChatModels data, Model item) async {
    if (writing || widget.remote.api.isDisplay) return;
    Haptics.set();
    setState(() => writing = true);
    try {
      final next = await widget.remote.favorite(data.toggle(item.id));
      data.favorites
        ..clear()
        ..addAll(next);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) setState(() => writing = false);
    }
  }

  void pick(Model model) {
    if (!model.enabled || writing) return;
    Haptics.set();
    Navigator.pop(context, model);
  }

  Widget _search(List<MenuLine> lines) => Padding(
    padding: const EdgeInsets.fromLTRB(16, 4, 16, 8),
    child: TextField(
      decoration: InputDecoration(
        hintText: context.words.aiModelSearch,
        isDense: true,
        contentPadding: const EdgeInsets.symmetric(vertical: 12),
        prefixIcon: const WpGlyph(Icons.search, size: 20),
      ),
      style: type(17, color: Tones.of(context).ink, optical: true),
      textInputAction: TextInputAction.search,
      onChanged: (s) {
        setState(() => query = s);
        if (widget.scroll.hasClients) widget.scroll.jumpTo(0);
      },
      onSubmitted: (_) {
        final hit = lines
            .whereType<PickLine>()
            .where((p) => p.model.enabled)
            .firstOrNull;
        if (hit != null) pick(hit.model);
      },
    ),
  );

  Widget _heading(String title, {String? note, Widget? mark}) => Padding(
    padding: const EdgeInsetsDirectional.fromSTEB(20, 20, 20, 9),
    child: Row(
      children: [
        if (mark != null) ...[mark, gap(9)],
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Semantics(
                header: true,
                child: text(
                  title,
                  PhoneType.row,
                  tracking: -.2,
                  weight: FontWeight.w600,
                ),
              ),
              if (note != null) text(note, PhoneType.note, color: muted),
            ],
          ),
        ),
      ],
    ),
  );

  Widget _line(ChatModels data, _Line item) {
    final line = item.line;
    return switch (line) {
      HeadingLine() => _heading(
        line.heading.label(context.words),
        note: line.note,
      ),
      AccountLine(:final account) => _heading(
        account.label,
        note: account.account,
        mark: ProviderMark.of(account.provider)?.glyph(20, tinted: true),
      ),
      MoreLine() => _GroupedRow(
        first: item.first,
        last: item.last,
        child: PhoneRow(
          context.words.aiModelShowAll(line.count),
          tint: Tones.of(context).accent,
          disclosure: false,
          onTap: () => setState(() => opened.add(line.key)),
        ),
      ),
      PickLine() => _GroupedRow(
        first: item.first,
        last: item.last,
        child: _ModelChoice(
          line,
          current: widget.current == line.model.id,
          starred: data.favorites.contains(line.model.id),
          pick: pick,
          star: data.large ? (model) => star(data, model) : null,
        ),
      ),
    };
  }

  Widget _item(ChatModels data, _Item item) => switch (item) {
    _Line() => _line(data, item),
    _Note(:final account) => Padding(
      padding: const EdgeInsetsDirectional.fromSTEB(20, 9, 20, 0),
      child: text(
        [
          account.cost,
          account.privacy,
        ].where((line) => line.isNotEmpty).map(_sentence).join(' '),
        PhoneType.note,
        color: muted,
        height: 1.3,
        tracking: -.1,
      ),
    ),
    _Connect() => Padding(
      padding: const EdgeInsets.only(top: 26),
      child: _GroupedRow(
        first: true,
        last: true,
        child: PhoneRow(
          context.words.aiConnectTitle,
          leading: WpGlyph(
            Icons.add_rounded,
            size: 22,
            color: Tones.of(context).accent,
          ),
          tint: Tones.of(context).accent,
          disclosure: false,
          onTap: widget.connect,
        ),
      ),
    ),
  };

  @override
  Widget build(BuildContext context) =>
      Pending(request, _catalog, retry: () => setState(() => request = load()));

  Widget _catalog(ChatModels data) {
    if (data.accounts.isEmpty) {
      return NoAccounts(scroll: widget.scroll, connect: widget.connect);
    }
    final current = widget.current ?? data.forThread(null)?.id;
    final lines = data.lines(current, query, opened, phone: true);
    final items = _items(
      lines,
      connect: widget.connect != null && query.isEmpty,
    );
    return Column(
      children: [
        if (data.large) _search(lines),
        Expanded(
          child: lines.isEmpty
              ? Center(
                  child: text(
                    context.words.aiModelNoMatch(query.trim()),
                    PhoneType.row,
                    color: muted,
                    align: TextAlign.center,
                  ),
                )
              : ListView.builder(
                  controller: widget.scroll,
                  keyboardDismissBehavior:
                      ScrollViewKeyboardDismissBehavior.onDrag,
                  padding: EdgeInsets.fromLTRB(
                    16,
                    0,
                    16,
                    24 + MediaQuery.paddingOf(context).bottom,
                  ),
                  itemCount: items.length,
                  itemBuilder: (_, i) => _item(data, items[i]),
                ),
        ),
      ],
    );
  }
}

class NoAccounts extends StatelessWidget {
  const NoAccounts({this.scroll, this.connect, super.key});
  final ScrollController? scroll;
  final VoidCallback? connect;
  @override
  Widget build(BuildContext context) => Center(
    child: SingleChildScrollView(
      controller: scroll,
      padding: const EdgeInsets.all(28),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text(
            context.words.composerNeedsAccount,
            PhoneType.row,
            color: muted,
            align: TextAlign.center,
            height: 1.35,
          ),
          if (connect != null) ...[
            gap(22),
            FilledButton(
              onPressed: connect,
              child: Text(context.words.aiConnectTitle),
            ),
          ],
        ],
      ),
    ),
  );
}

class _GroupedRow extends StatelessWidget {
  const _GroupedRow({
    required this.first,
    required this.last,
    required this.child,
  });
  final bool first, last;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    const corner = Radius.circular(24);
    final tone = Tones.of(context);
    return Material(
      color: preferenceSurface(context, elevated: true),
      clipBehavior: Clip.antiAlias,
      borderRadius: BorderRadius.vertical(
        top: first ? corner : Radius.zero,
        bottom: last ? corner : Radius.zero,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!first)
            Container(
              height: .6,
              margin: const EdgeInsets.symmetric(horizontal: 20),
              color: tone.ink.withValues(
                alpha: tone == Tones.contrast ? .55 : .135,
              ),
            ),
          child,
        ],
      ),
    );
  }
}

class _ModelChoice extends StatelessWidget {
  const _ModelChoice(
    this.line, {
    required this.current,
    required this.starred,
    required this.pick,
    this.star,
  });
  final PickLine line;
  final bool current, starred;
  final ValueChanged<Model> pick;
  final ValueChanged<Model>? star;

  String? _detail(ReaderStrings w) {
    final m = line.model;
    if (m.hint != null) return m.hint;
    final facts = [
      if (line.named) m.owner.label,
      if (m.free && !m.owner.free)
        w.aiModelFree
      else if (m.price != null)
        priced(w, m.price!),
      if (m.context != null && star != null)
        w.aiModelContext(w.figures(tokens(m.context!))),
    ];
    final about = line.named ? null : m.description;
    final parts = [?about, if (facts.isNotEmpty) facts.join(', ')];
    return parts.isEmpty ? null : parts.join('\n');
  }

  @override
  Widget build(BuildContext context) {
    final m = line.model, w = context.words;
    final tone = Tones.of(context);
    return PhoneRow(
      m.label,
      subtitle: _detail(w),
      selected: current,
      disclosure: false,
      tint: m.enabled ? null : tone.secondary,
      onTap: m.enabled ? () => pick(m) : null,
      trailing: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (current) const PhoneCheck(true),
          if (star != null && (m.enabled || starred))
            IconButton(
              tooltip: starred
                  ? w.aiModelUnstar(m.label)
                  : w.aiModelStar(m.label),
              onPressed: () => star!(m),
              icon: WpGlyph(
                starred ? Icons.star_rounded : Icons.star_border_rounded,
                size: 21,
                color: starred ? tone.accent : tone.secondary,
              ),
            ),
        ],
      ),
    );
  }
}
