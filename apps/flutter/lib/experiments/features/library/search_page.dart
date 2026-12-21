import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/wp_glyph.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import 'covers.dart';
import 'search_model.dart';
import 'search_results.dart';
import 'tv_keyboard.dart';

class SearchPage extends StatefulWidget {
  const SearchPage(this.d, {super.key, this.seriesOnly = false});
  final Display d;
  final bool seriesOnly;
  @override
  State<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends State<SearchPage> {
  late final nav = context.read<AppNavigation>();
  late final model = widget.seriesOnly
      ? SearchModel(nav.data.recall, seriesOnly: true, shared: widget.d.couch)
      : nav.data.search(widget.d.couch);
  late final input = TextEditingController(text: model.query);
  final focus = FocusNode();
  bool table = false;
  @override
  void initState() {
    super.initState();
    focus.addListener(_focus);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) model.refresh();
    });
  }

  void _focus() => setState(() {});
  @override
  void dispose() {
    focus.removeListener(_focus);
    focus.dispose();
    input.dispose();
    if (widget.seriesOnly) model.dispose();
    super.dispose();
  }

  void type(String value) {
    input.value = TextEditingValue(
      text: value,
      selection: TextSelection.collapsed(offset: value.length),
    );
    model.type(value);
  }

  void submit(String value) {
    type(value);
    model.submit();
    focus.unfocus();
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    return ChangeNotifierProvider.value(
      value: model,
      child: Padding(
        padding: EdgeInsets.fromLTRB(d.inset, d.top + 8, d.inset, d.bottom),
        child: ListenableBuilder(
          listenable: model,
          builder: (_, _) => Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (!d.short &&
                  !d.couch &&
                  !focus.hasFocus &&
                  model.query.isEmpty)
                text(
                  widget.seriesOnly ? 'Series' : 'Search',
                  d.split ? 39 : 32,
                  bold: true,
                ),
              _QueryBar(d, input, focus, submit, options, () => type('')),
              if (d.couch) const Divider(color: glass),
              if (!d.couch && focus.hasFocus) _Suggestions(model, submit),
              Expanded(
                child: Row(
                  children: [
                    if (d.couch)
                      SizedBox(
                        width: (d.w * .32).clamp(0, 466),
                        child: TvKeyboard(type),
                      ),
                    Expanded(child: SearchResults(d, submit, table: table)),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  void options() {
    unawaited(
      sheet(
        context,
        'Search options',
        Column(
          children: [
            for (final (i, label) in ['Relevance', 'Title', 'Author'].indexed)
              option(
                context,
                'Sort by $label',
                Icons.sort,
                () => model.sort(Ordering.values[i]),
                selected: model.order.index == i,
              ),
            option(
              context,
              'Table view',
              Icons.view_list,
              () => setState(() => table = !table),
              selected: table,
            ),
            if (model.canSearchNotes)
              option(
                context,
                'Include my notes',
                Icons.edit_note,
                model.toggleNotes,
                selected: model.includeNotes,
              ),
            if (!widget.seriesOnly)
              option(
                context,
                'Find a book by its words',
                Icons.document_scanner_outlined,
                () => nav.go(Destination.scan),
              ),
          ],
        ),
      ),
    );
  }
}

class _QueryBar extends StatelessWidget {
  const _QueryBar(
    this.d,
    this.input,
    this.focus,
    this.submit,
    this.options,
    this.clear,
  );
  final Display d;
  final TextEditingController input;
  final FocusNode focus;
  final ValueChanged<String> submit;
  final VoidCallback options, clear;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final model = context.watch<SearchModel>();
    final size = d.couch ? 72.0 : 44.0;
    return Row(
      children: [
        circle('Back', Icons.chevron_left, nav.back, flat: true, size: size),
        Expanded(
          child: Container(
            margin: const EdgeInsets.symmetric(vertical: 8),
            padding: const EdgeInsets.only(left: 14),
            decoration: pane(fill: d.couch ? Colors.transparent : glass),
            child: Row(
              children: [
                WpGlyph(Icons.search, size: d.meta * 1.28, color: muted),
                gap(6),
                Expanded(
                  child: TextField(
                    controller: input,
                    focusNode: focus,
                    onChanged: model.type,
                    onSubmitted: submit,
                    textInputAction: TextInputAction.search,
                    style: type(d.meta * 1.1),
                    decoration: InputDecoration(
                      isDense: true,
                      border: InputBorder.none,
                      hintText: model.seriesOnly
                          ? 'Search series'
                          : d.mobile
                          ? 'Search your library'
                          : 'Title, author or description',
                    ),
                  ),
                ),
                if (input.text.isNotEmpty)
                  circle(
                    'Clear search',
                    Icons.cancel_outlined,
                    clear,
                    flat: true,
                    size: size,
                  )
                else
                  circle(
                    'Voice search',
                    Icons.mic_none,
                    () => voice(context),
                    flat: true,
                    size: size,
                  ),
              ],
            ),
          ),
        ),
        if (d.couch)
          circle(
            'Use phone',
            Icons.phone_iphone,
            () => phone(context),
            size: size,
            flat: true,
          ),
        circle(
          'Search options',
          Icons.more_horiz,
          options,
          flat: true,
          size: size,
        ),
      ],
    );
  }

  void voice(BuildContext context) {
    const sample = 'The book about a lighthouse I read last winter';
    unawaited(
      sheet(
        context,
        'Voice search',
        Column(
          children: [
            text('Voice sample  ·  Mic off', 16, color: muted),
            gap(16),
            text(sample, 26, book: true),
            option(
              context,
              'Use sample',
              Icons.graphic_eq,
              () => submit(sample),
            ),
          ],
        ),
      ),
    );
  }

  void phone(BuildContext context) {
    unawaited(
      sheet(
        context,
        'Search from your phone',
        TextField(
          autofocus: true,
          textInputAction: TextInputAction.search,
          decoration: const InputDecoration(hintText: 'Simulate phone input'),
          onSubmitted: (s) {
            Navigator.pop(context);
            submit(s);
          },
        ),
      ),
    );
  }
}

class _Suggestions extends StatelessWidget {
  const _Suggestions(this.model, this.submit);
  final SearchModel model;
  final ValueChanged<String> submit;
  @override
  Widget build(BuildContext context) {
    final recent = model.query.isEmpty;
    final suggestions = recent ? model.recent : model.completions;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          for (final s in suggestions)
            action(
              s,
              recent ? Icons.history : Icons.search,
              () => submit(s),
              flat: true,
            ),
          if (recent && model.recent.isNotEmpty)
            action(
              'Clear all',
              null,
              model.resetPrivate,
              flat: true,
              tint: gold,
            ),
        ],
      ),
    );
  }
}
