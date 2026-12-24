# Official corpus (sharded merge)

Passed: 59/129  compile_error=4  compile_timeout=9  pass=59  runtime_error=44  timeout=13

| file | status | compile_s | run_s | message |
|---|---|---|---|---|
| addup.sd7 | timeout | 24.096 | 45.002 | exceeded 45s |
| bas7.sd7 | pass | 43.959 | 0.012 |  |
| bifurk.sd7 | runtime_error | 15.598 | 0.007 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| bigfiles.sd7 | pass | 23.87 | 0.019 |  |
| brainf7.sd7 | pass | 2.361 | 0.013 |  |
| calc7.sd7 | runtime_error | 15.701 | 0.011 | exit code 1: *** Uncaught exception INDEX_ERROR |
| carddemo.sd7 | runtime_error | 24.23 | 0.017 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| castle.sd7 | runtime_error | 15.664 | 0.036 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| cat.sd7 | pass | 15.718 | 0.009 |  |
| cellauto.sd7 | runtime_error | 23.647 | 0.018 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| celsius.sd7 | pass | 1.385 | 0.009 |  |
| chk_all.sd7 | runtime_error | 16.261 | 0.005 | exit code 1: *** Uncaught exception FILE_ERROR |
| chkarr.sd7 | compile_timeout | 180.039 | 0.0 | rs7c exceeded 180s |
| chkbig.sd7 | compile_timeout | 180.047 | 0.0 | rs7c exceeded 180s |
| chkbin.sd7 | pass | 80.508 | 0.045 |  |
| chkbitdata.sd7 | pass | 59.413 | 0.22 |  |
| chkbool.sd7 | pass | 11.79 | 0.01 |  |
| chkbst.sd7 | pass | 3.722 | 0.005 |  |
| chkchr.sd7 | pass | 25.572 | 0.064 |  |
| chkcmd.sd7 | pass | 3.328 | 0.97 |  |
| chkdb.sd7 | compile_timeout | 186.318 | 0.0 | rs7c exceeded 180s |
| chkdecl.sd7 | pass | 2.93 | 0.018 |  |
| chkenum.sd7 | pass | 8.009 | 0.015 |  |
| chkerr.sd7 | runtime_error | 12.936 | 0.007 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:EOF_ENCOUNTERED |
| chkexc.sd7 | pass | 3.448 | 0.035 |  |
| chkfil.sd7 | pass | 5.199 | 2.189 |  |
| chkflt.sd7 | compile_timeout | 182.644 | 0.0 | rs7c exceeded 180s |
| chkhent.sd7 | runtime_error | 1.178 | 0.018 | exit code 1: *** Uncaught exception FILE_ERROR |
| chkhsh.sd7 | pass | 30.278 | 0.542 |  |
| chkidx.sd7 | compile_timeout | 180.071 | 0.0 | rs7c exceeded 180s |
| chkint.sd7 | compile_timeout | 180.034 | 0.0 | rs7c exceeded 180s |
| chkjson.sd7 | pass | 12.787 | 0.02 |  |
| chkovf.sd7 | compile_timeout | 180.057 | 0.0 | rs7c exceeded 180s |
| chkprc.sd7 | pass | 30.458 | 0.066 |  |
| chkscan.sd7 | pass | 3.385 | 0.01 |  |
| chkset.sd7 | compile_timeout | 180.06 | 0.0 | rs7c exceeded 180s |
| chkstr.sd7 | compile_timeout | 180.013 | 0.0 | rs7c exceeded 180s |
| chktime.sd7 | pass | 15.914 | 0.01 |  |
| chktoml.sd7 | pass | 5.853 | 0.017 |  |
| clock.sd7 | runtime_error | 0.875 | 0.016 | exit code 1: *** Uncaught exception TYPE_ERROR |
| clock2.sd7 | timeout | 1.085 | 45.015 | exceeded 45s |
| clock3.sd7 | runtime_error | 1.301 | 0.008 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:White |
| cmpfil.sd7 | pass | 0.925 | 0.017 |  |
| comanche.sd7 | pass | 1.423 | 0.01 |  |
| confval.sd7 | pass | 1.583 | 0.009 |  |
| db7.sd7 | runtime_error | 2.139 | 0.018 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:exit_pic |
| diff7.sd7 | pass | 1.924 | 0.006 |  |
| dirtst.sd7 | runtime_error | 0.7 | 0.005 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openDirPath |
| dirx.sd7 | runtime_error | 0.834 | 0.009 | exit code 1: *** Uncaught exception FILE_ERROR |
| dnafight.sd7 | compile_error | 0.725 | 0.0 | rs7c exit 1: /work/references/seed7/prg/dnafight.sd7:99:29: error: expected 'attr' (found 'inout') |
| dragon.sd7 | runtime_error | 0.781 | 0.004 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| echo.sd7 | pass | 0.872 | 0.065 |  |
| eliza.sd7 | pass | 1.474 | 0.005 |  |
| err.sd7 | compile_error | 0.271 | 0.0 | rs7c exit 1: error: 'utf-8' codec can't decode byte 0xc0 in position 5672: invalid start byte |
| fannkuch.sd7 | timeout | 0.668 | 45.002 | exceeded 45s |
| fib.sd7 | pass | 0.885 | 0.034 |  |
| find7.sd7 | pass | 0.649 | 0.008 |  |
| findchar.sd7 | pass | 1.027 | 0.014 |  |
| fractree.sd7 | runtime_error | 1.032 | 0.006 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ftp7.sd7 | pass | 1.089 | 0.006 |  |
| ftpserv.sd7 | runtime_error | 0.83 | 0.018 | exit code 1: *** Uncaught exception INDEX_ERROR |
| gcd.sd7 | pass | 0.921 | 0.013 |  |
| gkbd.sd7 | runtime_error | 2.25 | 0.009 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:exit_pic |
| gtksvtst.sd7 | pass | 0.922 | 0.01 |  |
| hal.sd7 | runtime_error | 1.422 | 0.006 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openWindow |
| hamu.sd7 | timeout | 0.929 | 45.012 | exceeded 45s |
| hanoi.sd7 | pass | 0.775 | 0.017 |  |
| hd.sd7 | pass | 0.721 | 0.005 |  |
| hello.sd7 | pass | 0.632 | 0.01 |  |
| hilbert.sd7 | runtime_error | 0.67 | 0.005 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| ide7.sd7 | runtime_error | 1.322 | 0.008 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:label |
| kbd.sd7 | runtime_error | 0.544 | 0.009 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:keyDescription |
| klondike.sd7 | runtime_error | 1.383 | 0.008 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:cardBackside |
| lander.sd7 | runtime_error | 5.941 | 0.01 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| lst80bas.sd7 | pass | 1.147 | 0.013 |  |
| lst99bas.sd7 | pass | 1.126 | 0.009 |  |
| lstgwbas.sd7 | pass | 2.478 | 0.011 |  |
| mahjong.sd7 | runtime_error | 2.534 | 0.004 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:light_blue |
| make7.sd7 | pass | 0.676 | 0.008 |  |
| mandelbr.sd7 | runtime_error | 2.228 | 0.01 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| mind.sd7 | timeout | 0.879 | 45.002 | exceeded 45s |
| mirror.sd7 | runtime_error | 0.666 | 0.006 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:isOkay |
| ms.sd7 | runtime_error | 2.678 | 0.015 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openWindow |
| nicoma.sd7 | timeout | 1.032 | 45.009 | exceeded 45s |
| pac.sd7 | runtime_error | 1.219 | 0.01 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:openWindow |
| pairs.sd7 | runtime_error | 4.636 | 0.007 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:card_back_pic |
| panic.sd7 | runtime_error | 5.982 | 0.017 | exit code 1: *** Uncaught exception TYPE_ERROR |
| percolation.sd7 | runtime_error | 1.074 | 0.009 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| planets.sd7 | runtime_error | 7.804 | 0.006 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| portfwd7.sd7 | pass | 0.943 | 0.015 |  |
| prime.sd7 | pass | 0.673 | 0.018 |  |
| printpi1.sd7 | pass | 1.333 | 2.578 |  |
| printpi2.sd7 | pass | 0.808 | 0.42 |  |
| printpi3.sd7 | pass | 0.821 | 1.117 |  |
| pv7.sd7 | runtime_error | 4.168 | 0.005 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| queen.sd7 | timeout | 0.747 | 45.054 | exceeded 45s |
| rand.sd7 | timeout | 0.718 | 45.007 | exceeded 45s |
| raytrace.sd7 | runtime_error | 2.868 | 0.01 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:vector3d |
| rever.sd7 | timeout | 2.834 | 45.008 | exceeded 45s |
| roman.sd7 | pass | 1.829 | 0.034 |  |
| s7c.sd7 | compile_error | 0.826 | 0.0 | rs7c exit 1: /work/references/seed7/prg/s7c.sd7:42:11: error: cannot find include file 'comp/config.s7i' (searched: /work/references/seed7/p |
| s7check.sd7 | pass | 0.725 | 0.004 |  |
| savehd7.sd7 | pass | 4.213 | 0.017 |  |
| self.sd7 | pass | 1.757 | 0.016 |  |
| shisen.sd7 | runtime_error | 2.896 | 0.011 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:crown_pic |
| sl.sd7 | runtime_error | 3.936 | 0.122 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:cursor |
| snake.sd7 | runtime_error | 3.341 | 0.019 | exit code 1: *** Uncaught exception INDEX_ERROR |
| sokoban.sd7 | runtime_error | 2.226 | 0.035 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| spigotpi.sd7 | timeout | 1.243 | 45.002 | exceeded 45s |
| sql7.sd7 | pass | 2.994 | 0.006 |  |
| startrek.sd7 | timeout | 3.246 | 45.004 | exceeded 45s |
| sudoku7.sd7 | runtime_error | 4.952 | 0.008 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| sydir7.sd7 | pass | 3.353 | 0.007 |  |
| syntaxhl.sd7 | compile_error | 0.954 | 0.0 | rs7c exit 1: /work/references/seed7/prg/syntaxhl.sd7:80:41: error: malformed numeric escape (expected \<digits>;) |
| tak.sd7 | pass | 0.834 | 0.064 |  |
| tar7.sd7 | pass | 1.73 | 0.009 |  |
| tch.sd7 | pass | 2.25 | 0.004 |  |
| testfont.sd7 | runtime_error | 0.667 | 0.007 | exit code 1: *** Uncaught exception UNKNOWN_CONSTANT:stdFont10 |
| tet.sd7 | runtime_error | 2.249 | 0.009 | exit code 1: *** Uncaught exception TYPE_ERROR |
| tetg.sd7 | runtime_error | 1.274 | 0.012 | exit code 1: *** Uncaught exception TYPE_ERROR |
| toutf8.sd7 | pass | 1.221 | 0.009 |  |
| tst_cli.sd7 | pass | 1.077 | 0.037 |  |
| tst_srv.sd7 | timeout | 0.487 | 45.008 | exceeded 45s |
| wator.sd7 | runtime_error | 1.632 | 0.068 | exit code 1: *** Uncaught exception UNKNOWN_BUILTIN:screen |
| which.sd7 | pass | 1.23 | 0.012 |  |
| wiz.sd7 | runtime_error | 4.075 | 0.034 | exit code 1: *** Uncaught exception TYPE_ERROR |
| wordcnt.sd7 | pass | 0.568 | 0.005 |  |
| wrinum.sd7 | pass | 1.238 | 7.452 |  |
| wumpus.sd7 | timeout | 0.717 | 45.011 | exceeded 45s |
