import 'package:material_ui/material_ui.dart';

import 'studio/a2ui/story/home.dart';
import 'studio/a2ui/story/novel.dart';
import 'studio/a2ui/story/science.dart';
import 'studio/a2ui/story/tour.dart';
import 'ui/tones.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final asked = Uri.base.queryParameters;
  final data = asked['book'] == 'science' ? scienceStory : novelStory;
  final cover = await StoryCover.load(data);
  runApp(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      home: StoryTour(
        data: data,
        cover: cover,
        tones: asked['mode'] == 'light' ? Tones.paper : Tones.phoneDark,
      ),
    ),
  );
}
