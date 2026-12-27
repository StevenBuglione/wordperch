import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/plugin_views.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../panel_row.dart';
import 'node.dart';

export '../../data/plugin_views.dart';

void showReaderPlugin(
  BuildContext context,
  PluginViews views,
  PluginView view,
) => showPanel<void>(context, _PluginCard(views, view));

class PluginSurface extends StatefulWidget {
  const PluginSurface(this.views, {super.key});
  final PluginViews views;
  @override
  State<PluginSurface> createState() => _PluginSurfaceState();
}

class _PluginSurfaceState extends State<PluginSurface> {
  late Future<List<PluginView>> request = widget.views.load();
  @override
  void didUpdateWidget(PluginSurface oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.views.api != widget.views.api ||
        oldWidget.views.slot != widget.views.slot ||
        oldWidget.views.book != widget.views.book ||
        oldWidget.views.href != widget.views.href) {
      request = widget.views.load();
    }
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: request,
    builder: (context, snapshot) {
      final list = snapshot.data;
      if (snapshot.connectionState != ConnectionState.done ||
          list == null ||
          list.isEmpty) {
        return const SizedBox.shrink();
      }
      switch (widget.views.slot) {
        case PluginSlot.settings:
          return AccountGroup(context.words.settingsPluginSettings, [
            for (final v in list)
              PanelRow(
                ListTile(
                  title: Text(v.title),
                  trailing: const WpGlyph(Icons.chevron_right),
                  onTap: () => showPage<void>(
                    context,
                    Subpage.flowing(
                      (_) => v.title,
                      (context) => Align(
                        alignment: Alignment.topCenter,
                        child: ConstrainedBox(
                          constraints: BoxConstraints(
                            maxWidth: displayOf(context).couch ? 880 : 720,
                          ),
                          child: SingleChildScrollView(
                            padding: flowInsets(
                              context,
                              const EdgeInsets.all(20),
                            ),
                            child: _PluginCard(widget.views, v),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),
          ]);
        case PluginSlot.reader:
          return Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final v in list)
                PanelRow(
                  ListTile(
                    leading: const WpGlyph(Icons.extension_outlined),
                    title: Text(v.title),
                    onTap: () => showReaderPlugin(context, widget.views, v),
                  ),
                ),
            ],
          );
        case PluginSlot.home:
        case PluginSlot.details:
          return Center(
            child: ConstrainedBox(
              constraints: BoxConstraints(
                maxWidth: displayOf(context).couch ? 880 : 720,
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final v in list)
                    _PluginCard(widget.views, v, key: ObjectKey(v)),
                ],
              ),
            ),
          );
      }
    },
  );
}

class _PluginCard extends StatefulWidget {
  const _PluginCard(this.views, this.original, {super.key});
  final PluginViews views;
  final PluginView original;
  @override
  State<_PluginCard> createState() => _PluginCardState();
}

class _PluginCardState extends State<_PluginCard> {
  late PluginView? current = widget.original;
  Json? pending, optimistic;
  Future<void> act(Json node, {bool? on, String? value}) async {
    final before = current;
    if (before == null || pending != null) return;
    setState(() {
      pending = node;
      optimistic = {...node, 'on': ?on, 'selected': ?value};
    });
    try {
      final next = await widget.views.change(
        before,
        node,
        on: on,
        value: value,
      );
      if (mounted) current = next;
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      if (mounted) {
        setState(() {
          pending = null;
          optimistic = null;
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final view = current;
    if (view == null) return const SizedBox.shrink();
    final body = ViewPart(
      view.node,
      pending == null ? act : null,
      pending: pending,
      optimistic: optimistic,
    );
    if (widget.views.slot == PluginSlot.settings) return body;
    if (widget.views.slot == PluginSlot.reader) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: [
          Semantics(
            header: true,
            child: text(
              view.title,
              displayOf(context).couch ? 28 : 20,
              bold: true,
            ),
          ),
          gap(14),
          body,
        ],
      );
    }
    return Padding(
      padding: const EdgeInsets.only(top: 20),
      child: Ink(
        decoration: pane(radius: 20),
        child: Padding(
          padding: const EdgeInsets.all(18),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Semantics(
                header: true,
                child: text(
                  view.title,
                  displayOf(context).couch ? 28 : 20,
                  bold: true,
                ),
              ),
              gap(12),
              body,
            ],
          ),
        ),
      ),
    );
  }
}
