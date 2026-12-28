import 'package:material_ui/material_ui.dart';

import '../../approval/provider_mark.dart';
import '../../domain/marketplace.dart';
import '../../kit.dart';
import '../../ui/unbroken.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../admin/agent_program_row.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';

bool largeText(BuildContext context) =>
    MediaQuery.textScalerOf(context).scale(10) > 13;

class MarketIcon extends StatelessWidget {
  const MarketIcon(this.name, {this.side = 40, super.key});
  final String name;
  final double side;

  static (IconData, Color) _drawn(String name) => switch (name) {
    'stump' => (Icons.library_books_outlined, const Color(0xffff8b12)),
    'open_library' => (Icons.menu_book_outlined, const Color(0xff3979ea)),
    'kavita' => (Icons.menu_book_outlined, const Color(0xff4ac694)),
    's3_storage' => (Icons.cloud_outlined, const Color(0xff2f80ed)),
    'voice_service' => (Icons.mic_none, const Color(0xff8b5cf6)),
    'music' => (Icons.music_note, const Color(0xffef3261)),
    'film' => (Icons.movie_outlined, const Color(0xff5e5ce6)),
    'voice' => (Icons.graphic_eq, const Color(0xffef3261)),
    _ => (Icons.extension_outlined, const Color(0xff00a5b9)),
  };

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final mark = ProviderMark.of(name);
    final (icon, color) = _drawn(name);
    final plain = tone == Tones.contrast;
    return ExcludeSemantics(
      child: Container(
        width: side,
        height: side,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(side * .26),
          border: plain ? Border.all(color: tone.control) : null,
          color: mark == null || plain
              ? null
              : tone == Tones.paper
              ? const Color(0xfff1f1f4)
              : const Color(0xff3a3a3d),
          gradient: mark != null || plain
              ? null
              : LinearGradient(
                  begin: Alignment.topCenter,
                  end: Alignment.bottomCenter,
                  colors: [Color.lerp(color, Colors.white, .14)!, color],
                ),
        ),
        child: mark == null
            ? WpGlyph(icon, size: side * .6, color: Colors.white)
            : DefaultTextStyle.merge(
                style: TextStyle(color: tone.ink),
                child: mark.glyph(side * .6, tinted: true),
              ),
      ),
    );
  }
}

class MarketCapsule extends StatelessWidget implements WordedEnd {
  const MarketCapsule(this.label, this.run, {this.about, this.fill, super.key});
  final Color? fill;
  final String label;
  final String? about;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return TextButton(
      onPressed: run,
      style: TextButton.styleFrom(
        backgroundColor: fill ?? tones.surface(context),
        foregroundColor: tones.accent,
        shape: const StadiumBorder(),
        alignment: Alignment.center,
        minimumSize: const Size(74, 34),
        visualDensity: VisualDensity.standard,
        tapTargetSize: MaterialTapTargetSize.padded,
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
        textStyle: type(15, weight: FontWeight.w600, tracking: -.1),
      ),
      child: Text(
        label,
        semanticsLabel: about == null ? null : '$label, $about',
      ),
    );
  }
}

class MarketButton extends StatelessWidget {
  const MarketButton(this.label, this.run, {this.quiet = false, super.key});
  final String label;
  final VoidCallback? run;
  final bool quiet;

  @override
  Widget build(BuildContext context) {
    final style = ButtonStyle(
      minimumSize: const WidgetStatePropertyAll(Size.fromHeight(50)),
      alignment: Alignment.center,
      shape: const WidgetStatePropertyAll(StadiumBorder()),
      padding: const WidgetStatePropertyAll(
        EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      ),
      textStyle: WidgetStatePropertyAll(
        type(17, weight: FontWeight.w600, tracking: -.2),
      ),
    );
    final child = Unbroken.of(
      context,
      Text(label, textAlign: TextAlign.center),
    );
    return quiet
        ? OutlinedButton(onPressed: run, style: style, child: child)
        : FilledButton(onPressed: run, style: style, child: child);
  }
}

String categoryName(ReaderStrings w, MarketplaceCategory category) =>
    switch (category) {
      MarketplaceCategory.ai => w.marketAi,
      MarketplaceCategory.voices => w.marketVoices,
      MarketplaceCategory.libraries => w.marketLibraries,
      MarketplaceCategory.bookDetails => w.marketBookDetails,
      MarketplaceCategory.other => w.marketOther,
    };

String stateName(ReaderStrings w, MarketplaceItem item) => switch (item.state) {
  MarketplaceState.get => w.marketGet,
  MarketplaceState.installing => w.marketInstalling,
  MarketplaceState.stopped => w.marketStopped,
  MarketplaceState.installed => w.marketInstalled,
  MarketplaceState.update => w.marketUpdateReady,
  MarketplaceState.needsApproval => w.marketNeedsYou,
  MarketplaceState.needsSettings => w.marketNeedsSetup,
  MarketplaceState.off => w.marketOff,
  MarketplaceState.failed => w.marketFailed,
  MarketplaceState.blocked => w.marketBlocked,
  MarketplaceState.unavailable => w.marketUnavailable,
};

String makers(ReaderStrings w, MarketplaceItem item) => switch (item.program) {
  final program? => w.marketMakers(program.vendor, item.maker),
  null => w.marketMaker(item.maker),
};

Color stateColor(BuildContext context, MarketplaceState state) {
  final colors = ProgramTones(context);
  return switch (state) {
    MarketplaceState.failed || MarketplaceState.blocked => colors.bad,
    MarketplaceState.stopped ||
    MarketplaceState.needsApproval ||
    MarketplaceState.needsSettings => colors.warn,
    _ => Tones.of(context).secondary,
  };
}

class MarketSaid {
  const MarketSaid._(this.about, this.label, this.aside);

  factory MarketSaid.of(
    BuildContext context,
    MarketplaceItem item,
    PluginPowers powers, {
    required bool summary,
  }) {
    final w = context.words;
    final large = largeText(context);
    final action = item.allowed(powers);
    final label = switch (action) {
      MarketplaceAction.get => w.marketGet,
      MarketplaceAction.update => w.marketUpdate,
      MarketplaceAction.approve => w.marketReview,
      _ => null,
    };
    final status = stateName(w, item);
    final plain = !summary && item.state == MarketplaceState.installed;
    final about = [
      if (summary) (item.isMissing ? item.problem : null) ?? item.summary,
      if (!plain &&
          (large ||
              action == MarketplaceAction.approve ||
              !summary && label == null))
        status,
    ];
    return MarketSaid._(
      about.isEmpty ? null : about.join('\n'),
      large ? null : label,
      !large && label == null && summary && !item.isMissing ? status : null,
    );
  }

  final String? about, label, aside;
}

class MarketRow extends StatelessWidget {
  const MarketRow(
    this.item,
    this.open, {
    required this.powers,
    this.summary = true,
    super.key,
  });
  final MarketplaceItem item;
  final VoidCallback open;
  final PluginPowers powers;
  final bool summary;

  @override
  Widget build(BuildContext context) {
    final large = largeText(context);
    final said = MarketSaid.of(context, item, powers, summary: summary);
    return PhoneRow(
      item.name_,
      leading: large ? null : MarketIcon(item.icon),
      subtitle: said.about,
      onTap: open,
      disclosure: said.label == null,
      trailing: switch ((said.label, said.aside)) {
        (final label?, _) => MarketCapsule(label, open, about: item.name_),
        (_, final aside?) => ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 112),
          child: text(
            aside,
            PhoneType.detail,
            align: TextAlign.end,
            color: stateColor(context, item.state),
          ),
        ),
        _ => null,
      },
    );
  }
}

class MarketPoints extends StatelessWidget {
  const MarketPoints(this.title, this.points, {this.icon, super.key});
  final String title;
  final List<String> points;
  final IconData? icon;

  @override
  Widget build(BuildContext context) => points.isEmpty
      ? const SizedBox.shrink()
      : PhoneGroup(
          [
            for (final point in points)
              Padding(
                padding: const EdgeInsetsDirectional.fromSTEB(20, 13, 18, 13),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    if (icon case final glyph? when !largeText(context)) ...[
                      Padding(
                        padding: const EdgeInsets.only(top: 1),
                        child: ExcludeSemantics(
                          child: WpGlyph(
                            glyph,
                            size: 20,
                            color: Tones.of(context).accent,
                          ),
                        ),
                      ),
                      const SizedBox(width: 12),
                    ],
                    Expanded(child: text(point, PhoneType.row, tracking: -.12)),
                  ],
                ),
              ),
          ],
          title: title,
          indent: icon == null || largeText(context) ? 20 : 52,
        );
}
