import 'package:flutter_test/flutter_test.dart';
import 'package:veltrunox_app/features/mixer/mixer_texts.dart';
import 'package:veltrunox_app/features/mixer/stem_models.dart';
import 'package:veltrunox_app/shared_ui/app_language.dart';

void main() {
  tearDown(() => AppLanguage.current = AppLanguage.de);

  for (final language in AppLanguage.values) {
    group('the texts of the mix in ${language.code}', () {
      setUp(() => AppLanguage.current = language);

      test('every text is filled', () {
        final texts = [
          MixerTexts.preparingStems(40),
          MixerTexts.none,
          MixerTexts.loading,
          MixerTexts.split,
          MixerTexts.noSplitModel(downloadable: true),
          MixerTexts.noSplitModel(downloadable: false),
          MixerTexts.deleteSet,
          MixerTexts.deleteTitle,
          MixerTexts.deleteMessage('bs4'),
          MixerTexts.delete,
          MixerTexts.splitting(0),
          MixerTexts.splitting(30),
          MixerTexts.createRegions,
          MixerTexts.creatingRegions(0),
          MixerTexts.creatingRegions(30),
          MixerTexts.regionsCreated,
          MixerTexts.import,
          MixerTexts.export,
          MixerTexts.cancel,
          MixerTexts.replaceTitle,
          MixerTexts.replaceMessage,
          MixerTexts.replace,
          MixerTexts.imported('Song', 4, 12),
          MixerTexts.exported,
          MixerTexts.volumeOf('drums'),
          MixerTexts.soloOf('drums'),
          MixerTexts.muteOf('drums'),
          MixerTexts.muted,
          MixerTexts.notInSolo,
          MixerTexts.toStemsPage,
          MixerTexts.zoomIn,
          MixerTexts.zoomOut,
          MixerTexts.fit,
        ];

        for (final text in texts) {
          expect(text.trim(), isNotEmpty);
        }
      });

      test('the splitting says where a model is got only when it can be', () {
        expect(
          MixerTexts.noSplitModel(downloadable: true),
          isNot(MixerTexts.noSplitModel(downloadable: false)),
        );
      });

      test('every model has its own name', () {
        final names = {
          for (final model in SplitModel.values) MixerTexts.splitModel(model),
        };

        expect(names, hasLength(SplitModel.values.length));
      });

      test('a set is named by its model, else as it is', () {
        expect(
          MixerTexts.setName(SplitModel.mel4.name),
          MixerTexts.splitModel(SplitModel.mel4),
        );
        expect(MixerTexts.setName('imported'), isNot('imported'));
        expect(MixerTexts.setName('something-else'), 'something-else');
      });

      test('the structure model is named apart from the splitting', () {
        expect(MixerTexts.modelName('structure'), isNot('structure'));
        expect(
          MixerTexts.modelName(SplitModel.bs4.name),
          MixerTexts.splitModel(SplitModel.bs4),
        );
      });

      test('the numbers appear in the texts', () {
        expect(MixerTexts.preparingStems(40), contains('40'));
        expect(MixerTexts.splitting(30), contains('30'));
        expect(MixerTexts.creatingRegions(30), contains('30'));
        expect(
          MixerTexts.imported('Song', 4, 12),
          allOf(contains('4'), contains('12')),
        );
      });
    });
  }
}
