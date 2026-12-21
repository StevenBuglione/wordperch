import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart' show ScrollCacheExtent;

import '../../data/conversations.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import 'model_line.dart';
import 'phone_sheet.dart';

Future<Model?> openModels(
  BuildContext context,
  Conversations remote,
  ModelId? selected, {
  required void Function(ChatModels) loaded,
  VoidCallback? connect,
  Widget? accountList,
}) {
  final d = displayOf(context);
  ModelMenu body([ScrollController? scroll]) => ModelMenu(
    remote,
    selected,
    loaded: loaded,
    connect: connect,
    accountList: accountList,
    sheetScroll: scroll,
  );
  if (d.touchTools) {
    return showChatSheet<Model>(context, context.words.aiModelSheetTitle, body);
  }
  return showDialog<Model>(
    context: context,
    builder: (c) => Dialog(
      backgroundColor: Tones.of(c).raised,
      insetPadding: const EdgeInsets.all(20),
      child: SizedBox(
        width: d.couch ? 820 : 560,
        height: d.couch ? 1080 : 720,
        child: body(),
      ),
    ),
  );
}

class ModelMenu extends StatefulWidget {
  const ModelMenu(
    this.remote,
    this.current, {
    required this.loaded,
    this.connect,
    this.accountList,
    this.sheetScroll,
    super.key,
  });
  final Conversations remote;
  final ModelId? current;
  final ScrollController? sheetScroll;
  final ValueChanged<ChatModels> loaded;
  final VoidCallback? connect;
  final Widget? accountList;
  @override
  State<ModelMenu> createState() => _ModelMenuState();
}

class _ModelMenuState extends State<ModelMenu> {
  late Future<ChatModels> request = load();
  final localScroll = ScrollController();
  ScrollController get scroll => widget.sheetScroll ?? localScroll;
  final landing = GlobalKey();
  bool positioned = false;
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

  @override
  void dispose() {
    localScroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final d = displayOf(context), tv = d.couch;
    final compact =
        MediaQuery.sizeOf(context).height -
            MediaQuery.viewInsetsOf(context).bottom <
        240;
    return Padding(
      padding: EdgeInsets.symmetric(
        horizontal: tv ? 28 : 14,
        vertical: d.touchTools ? 0 : 10,
      ),
      child: Column(
        children: [
          if (!compact && widget.sheetScroll == null)
            Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      context.words.aiModelSheetTitle,
                      tv ? 30 : 20,
                      bold: true,
                    ),
                  ),
                ),
                IconButton(
                  style: IconButton.styleFrom(
                    minimumSize: const Size.square(44),
                    visualDensity: VisualDensity.standard,
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                  tooltip: context.words.commonClose,
                  onPressed: () => Navigator.pop(context),
                  icon: const WpGlyph(Icons.close),
                ),
              ],
            ),
          Expanded(
            child: Pending(request, (data) {
              if (data.accounts.isEmpty) {
                return Notice(
                  context.words.clientNoConnectedModelIsAvailableForThis,
                );
              }
              final current = widget.current ?? data.forThread(null)?.id;
              final lines = data.lines(current, query, opened);
              if (d.touchTools &&
                  data.accounts.length == 1 &&
                  data.accounts.single.models.length <= 6) {
                final firstAccount = lines.indexWhere(
                  (line) => line is AccountLine,
                );
                if (firstAccount > 0) lines.removeRange(0, firstAccount);
              }
              final chosen = lines
                  .whereType<PickLine>()
                  .where(
                    (p) => p.model.enabled && !p.named && p.model.id == current,
                  )
                  .firstOrNull;
              final first =
                  chosen ??
                  lines
                      .whereType<PickLine>()
                      .where((p) => p.model.enabled)
                      .firstOrNull;
              final index = chosen == null ? -1 : lines.indexOf(chosen);
              final reveal = !positioned && (index > 8 || tv && index >= 0);
              if (!positioned) {
                positioned = true;
                if (reveal) {
                  WidgetsBinding.instance.addPostFrameCallback((_) {
                    final target = landing.currentContext;
                    if (!mounted || target == null || query.isNotEmpty) return;
                    Scrollable.ensureVisible(target, alignment: .32);
                    setState(() {});
                  });
                }
              }
              void pick(Model row) {
                if (row.enabled && !writing) Navigator.pop(context, row);
              }

              return Column(
                children: [
                  Row(
                    children: [
                      Expanded(
                        child: TextField(
                          autofocus: !tv && !d.touchTools,
                          decoration: InputDecoration(
                            labelText: context.words.aiModelSearch,
                            prefixIcon: const WpGlyph(Icons.search),
                          ),
                          textInputAction: TextInputAction.search,
                          onChanged: (s) {
                            setState(() => query = s);
                            if (scroll.hasClients) scroll.jumpTo(0);
                          },
                          onSubmitted: (_) {
                            final hit = lines
                                .whereType<PickLine>()
                                .where((p) => p.model.enabled)
                                .firstOrNull;
                            if (hit != null) pick(hit.model);
                          },
                        ),
                      ),
                      if (compact && widget.sheetScroll == null)
                        IconButton(
                          style: IconButton.styleFrom(
                            minimumSize: const Size.square(44),
                            visualDensity: VisualDensity.standard,
                            tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                          ),
                          tooltip: context.words.commonClose,
                          onPressed: () => Navigator.pop(context),
                          icon: const WpGlyph(Icons.close),
                        ),
                    ],
                  ),
                  Expanded(
                    child: lines.isEmpty
                        ? Center(
                            child: Text('No models match “${query.trim()}”'),
                          )
                        : ListView.builder(
                            controller: scroll,
                            scrollCacheExtent: reveal
                                ? const ScrollCacheExtent.pixels(
                                    double.maxFinite,
                                  )
                                : null,
                            itemCount: lines.length,
                            itemBuilder: (c, index) {
                              final row = lines[index];
                              switch (row) {
                                case HeadingLine():
                                  return Padding(
                                    padding: const EdgeInsets.fromLTRB(
                                      12,
                                      14,
                                      12,
                                      5,
                                    ),
                                    child: Column(
                                      crossAxisAlignment:
                                          CrossAxisAlignment.start,
                                      children: [
                                        Semantics(
                                          header: true,
                                          child: text(
                                            row.title,
                                            tv ? 22 : 14,
                                            bold: true,
                                            color: muted,
                                          ),
                                        ),
                                        if (row.note != null)
                                          text(
                                            row.note!,
                                            tv ? 20 : 13,
                                            color: muted,
                                          ),
                                      ],
                                    ),
                                  );
                                case AccountLine():
                                  return AccountHeading(row.account);
                                case MoreLine():
                                  return PanelRow(
                                    ListTile(
                                      title: Text('Show all ${row.count}'),
                                      trailing: const WpGlyph(
                                        Icons.expand_more,
                                      ),
                                      onTap: () =>
                                          setState(() => opened.add(row.key)),
                                    ),
                                  );
                                case PickLine():
                                  return ModelRow(
                                    row,
                                    key: row == chosen ? landing : null,
                                    first: row == first,
                                    current: current == row.model.id,
                                    starred: data.favorites.contains(
                                      row.model.id,
                                    ),
                                    pick: () => pick(row.model),
                                    toggle: writing
                                        ? null
                                        : () => star(data, row.model),
                                  );
                              }
                            },
                          ),
                  ),
                ],
              );
            }, retry: () => setState(() => request = load())),
          ),
          if (!tv && !compact && widget.connect != null)
            ListTile(
              leading: const WpGlyph(Icons.add),
              title: Text(context.words.aiConnectTitle),
              onTap: () {
                if (widget.accountList case final accounts?) {
                  showChatDetail(
                    context,
                    context.words.aiConnectTitle,
                    accounts,
                  );
                } else {
                  Navigator.pop(context);
                }
                widget.connect!();
              },
            ),
        ],
      ),
    );
  }
}
