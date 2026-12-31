import {run,tests} from './core.js';
process.exitCode=await run(tests)?1:0;
