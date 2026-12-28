import 'package:material_ui/material_ui.dart';

import '../../data/conversations.dart';
import '../../kit.dart';
import '../../ui/spoken_barrier.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import 'chat_words.dart';
import 'model_line.dart';
import 'no_accounts.dart';

Future<Model?> openModels(
  BuildContext context,
  Conversations remote,
  ModelId? selected, {
  required void Function(ChatModels) loaded,
  VoidCallback? connect,
  Widget? accountList,
}) {
  return showSpokenDialog<Model>(
    context: context,
    builder: (c) => Dialog(
      backgroundColor: Tones.of(c).raised,
      insetPadding: const EdgeInsets.all(20),
      child: SizedBox(
        width: 820,
        height: 1080,
        child: ModelMenu(remote, selected, loaded: loaded),
      ),
    ),
  );
}

class ModelMenu extends StatefulWidget {
  const ModelMenu(this.remote, this.current, {required this.loaded, super.key});
  final Conversations remote;
  final ModelId? current;
  final ValueChanged<ChatModels> loaded;

  @override
  State<ModelMenu> createState() => _ModelMenuState();
}

class _ModelMenuState extends State<ModelMenu> {
  late Future<ChatModels> request = load();
  final scroll = ScrollController();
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

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final compact =
        MediaQuery.sizeOf(context).height -
            MediaQuery.viewInsetsOf(context).bottom <
        240;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 10),
      child: Column(
        children: [
          if (!compact)
            Row(
              children: [
                Expanded(
                  child: Semantics(
                    header: true,
                    child: text(
                      context.words.aiModelSheetTitle,
                      30,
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
                return const NoAccounts();
              }
              final current = widget.current ?? data.forThread(null)?.id;
              final lines = data.lines(current, query, opened);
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
              final reveal = !positioned && index >= 0;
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
                          decoration: InputDecoration(
                            labelText: context.words.aiModelSearch,
                            hintText: context.words.aiModelSearch,
                            floatingLabelBehavior: FloatingLabelBehavior.never,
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
                      if (compact)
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
                            child: Text(
                              context.words.aiModelNoMatch(query.trim()),
                            ),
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
                                            row.heading.label(context.words),
                                            22,
                                            bold: true,
                                            color: muted,
                                            phone: PhoneText.second,
                                          ),
                                        ),
                                        if (row.note != null)
                                          text(row.note!, 20, color: muted),
                                      ],
                                    ),
                                  );
                                case AccountLine():
                                  return AccountHeading(row.account);
                                case MoreLine():
                                  return PanelRow(
                                    ListTile(
                                      title: Text(
                                        context.words.aiModelShowAll(row.count),
                                      ),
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
                                  );
                              }
                            },
                          ),
                  ),
                ],
              );
            }, retry: () => setState(() => request = load())),
          ),
        ],
      ),
    );
  }
}
