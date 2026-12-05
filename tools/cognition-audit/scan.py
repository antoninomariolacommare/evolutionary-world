import pathlib,json,re,collections
import argparse
parser=argparse.ArgumentParser(description="Compare action templates and summarise existing checkpoint files.")
parser.add_argument("output", type=pathlib.Path)
parser.add_argument("snapshots", nargs="+", type=pathlib.Path)
args=parser.parse_args()
repo=pathlib.Path(__file__).resolve().parents[2]
out=args.output
out.mkdir(parents=True,exist_ok=True)
counts={}
for name in ['self_improvement','relationships_deep','dreamwork','emotion_deep','self_care','education']:
 files=[p for p in (repo/'crates/sim-core/src/sim/actions'/name).glob('*.rs') if p.name!='mod.rs']
 groups=collections.defaultdict(list)
 for p in files:
  s=re.sub(r'"(?:\\.|[^"\\])*"','"TEXT"',p.read_text());groups[s].append(p.stem)
 counts[name]={'files':len(files),'largest_identical_except_strings':max(map(len,groups.values()),default=0),'groups':sorted(groups.values(),key=len,reverse=True)}
(out/'action-families.json').write_text(json.dumps(counts,indent=2)+'\n')
for k,v in counts.items():print(k,v['files'],v['largest_identical_except_strings'])
paths=[str(p) for p in args.snapshots]
fields=['food_memory','water_memory','danger_memory','q_table','learning_trace','life_log','thought_history','conversations','friends','org_trust','anchor_events','memories','traits','runtime','skills','work_feelings']
result=[]
for p in paths:
 s=json.loads(pathlib.Path(p).read_text());people=[o for o in s['organisms'] if o['alive']];r={'file':p,'tick':s.get('tick_count',s.get('tick')),'living':len(people),'retained':len(s['organisms'])}
 print('snapshot',p,'keys',list(s)[:8]); print('org fields',[k for k in people[0] if any(x in k for x in ['mem','skill','q_','runtime'])])
 stats={}
 for f in fields:
  if f not in people[0]:continue
  values=[o.get(f, {}) for o in people]
  if f=='memories':
   vals=[len(v['entries']) for v in values];kinds=collections.Counter(e['kind'] for v in values for e in v['entries']);stats['memory_kinds']=dict(kinds)
   tops=collections.Counter(max(v['entries'],key=lambda e:e['salience'])['kind'] for v in values if v['entries']);stats['top_memory_kind']=dict(tops)
  elif isinstance(values[0],(list,dict)):vals=list(map(len,values))
  else:continue
  vals.sort();stats[f]={'min':min(vals),'median':vals[len(vals)//2],'max':max(vals),'mean':sum(vals)/len(vals),'json_bytes_total':sum(len(json.dumps(v,separators=(',',':')).encode()) for v in values)}
 r['stats']=stats;r['decision_counts']=s.get('decision_counts');result.append(r)
(out/'natural-snapshots.json').write_text(json.dumps(result,indent=2)+'\n')
