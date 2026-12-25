# Search experiments on the pinned dev split

## File coherence ablation — registered before running

Corrected baseline `c186281`, `-k 10`, seed 42. Of 17 missed file winners, nine never led in either channel or fusion and only one missed both cutoffs. The largest repeated *single-stage displacement* is the file boost: #116, #129 and #152 (all NL), each a fusion winner displaced at file aggregation on both original and corrected traces. Disable only `boost_multi_chunk_files`. Expect fusion order to survive the file stage and at least one target to survive to rank 1. Later boosts may reproduce the losses. Reject on any promotion gate failure, including against `e23c3d8`; do not tune on holdout.

The trace ablation recovered #129 and #152 but not #116 (displaced again at sibling). It lost #113's method at rank 1 (1→5), despite retaining its file. All three file displacements were unanimous channel leaders. Before the next trial: test a smaller 5% coherence budget instead of 20%, retaining a nonzero tie-breaker to protect #113 while letting stronger fusion margins survive on #129/#152 and reducing the #159 displacement. No other boosts change. Reject on the same gates.

5% rescued #129 and #159 but still lost #113 (implementation 1→5), so it fails. A distinct test: preserve the original 20% within-file advantage of the fusion leader but remove the **cross-file** bias toward files with many candidates. Give each file leader the same bonus, independent of its aggregate score. Expect no file winner change at the file stage, recovery of #129/#152 as with no boost, and retention of #113. Check #159 and all regressions against both baselines. No other changes.

## Independent representation trials — registered before running

On the corrected baseline #119 is rank 50 dense, #173 is 14 and #175 is 5; #179 is below both cutoffs. File aggregation alone cannot fix their channel ranks. Compare dense-only, path-free scope control against a bounded signature plus first leading doc sentence on single scoped methods. Expect improved semantic ranks on #119/#173/#175; #179 tests the limits of the recipe. No edits to raw chunks, sparse inputs, fusion or query weights. Check truncation, cold/warm reuse and related queries independently. Only test blends if long bodies dilute useful metadata. Reject on the same gates. No tuning on holdout.

Uniform bonus: #152 recovered but #119 lost a scenario top hit; reject. Scope lost #180. Method prefix changed no final relevant ranks: #119 dense 50→48, #173 14→14, #175 5→4, #179 111→95. Only two dense inputs truncated, both in Zustand. Test dilution rather than truncation: a single short signature is small compared to the long #119 and #173 bodies. Independently compare method metadata blended at 0.15 and 0.30 with normalized body vectors. Expect improved semantic placement of these members; require the same end-to-end gates. No combination with file ablations.
