import 'dart:typed_data';

import 'package:veltrunox_app/features/mixer/mixer_source.dart';
import 'package:veltrunox_app/features/mixer/stem_models.dart';
import 'package:veltrunox_app/features/waveform/waveform_source.dart';

/// Answers with stems of the given names and takes no action.
class FakeStemSource implements MixerSource {
  FakeStemSource([this.names = const []]);

  final List<String> names;

  @override
  Future<StemOverview> stems(int recordingId) async => StemOverview(
    stems: [for (final name in names) Stem(name: name, key: name)],
    sets: const ['demucs4'],
    selectedSet: 'demucs4',
    splitModels: const {'demucs4', 'demucs6'},
  );

  @override
  Future<void> split(int recordingId, SplitModel model) async {}
  @override
  Future<void> createRegions(int recordingId) async {}
  @override
  Future<LoadedWaveform?> waveform(int recordingId, int stem) async => null;
  @override
  Future<ImportedStems> importPackage(Uint8List package) =>
      throw UnimplementedError();
  @override
  Future<Uint8List> exportPackage(int recordingId) =>
      throw UnimplementedError();
  @override
  Future<void> select(int recordingId, String set) async {}
  @override
  Future<void> remove(int recordingId, String set) async {}
}
